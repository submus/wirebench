//! Wirebench simulation engine.
//!
//! The UI sends the whole network as JSON; the engine works out where a packet
//! goes, hop by hop, and why it stops if it fails. It stays deliberately simple
//! but covers what a first networking course needs:
//!
//! * layer 2: switches flood frames inside a VLAN; ports are access or trunk (802.1Q);
//! * layer 3: connected networks, sub-interfaces (router on a stick) and static routes;
//! * services: DHCP (with relay through a router) and DNS, in [`dhcp`] and [`dns`];
//! * a per-device command line, in [`cli`].
//!
//! The engine is stateless: every call gets the full network. DHCP leases are
//! returned to the UI, which writes them onto the client device.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

pub mod cli;
pub mod dhcp;
pub mod dns;
pub mod hops;
pub mod ip;
pub mod lab;
use ip::{net_of, parse_ip, same_net};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Pc,
    Server,
    Switch,
    Router,
}

impl Kind {
    /// PCs and servers: one interface, a gateway, no forwarding.
    pub fn is_host(self) -> bool {
        matches!(self, Kind::Pc | Kind::Server)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PortMode {
    #[default]
    Access,
    Trunk,
}

/// An interface. On routers the map key can also name a sub-interface such as
/// `g0.10`, which sends and receives frames tagged with `vlan` on port `g0`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Iface {
    #[serde(default)]
    pub ip: String,
    #[serde(default = "default_prefix")]
    pub prefix: u8,
    /// Switch ports: access (one VLAN, untagged) or trunk (many VLANs, tagged).
    #[serde(default)]
    pub mode: PortMode,
    /// Switch access port: its VLAN. Router sub-interface: its 802.1Q tag.
    #[serde(default = "one")]
    pub vlan: u16,
    /// Trunk port: the VLAN carried untagged.
    #[serde(default = "one")]
    pub native: u16,
    /// Trunk port: VLANs allowed across it. Empty means all.
    #[serde(default)]
    pub allowed: Vec<u16>,
    /// Administratively down.
    #[serde(default)]
    pub shutdown: bool,
    /// Router interface: relay DHCP broadcasts heard here to this server address.
    #[serde(default)]
    pub helper: String,
}
fn default_prefix() -> u8 {
    24
}
fn one() -> u16 {
    1
}
impl Default for Iface {
    fn default() -> Self {
        Self { ip: String::new(), prefix: 24, mode: PortMode::Access, vlan: 1, native: 1, allowed: vec![], shutdown: false, helper: String::new() }
    }
}
impl Iface {
    pub fn with_ip(ip: &str, prefix: u8) -> Self {
        Self { ip: ip.into(), prefix, ..Default::default() }
    }
    fn has_ip(&self) -> bool {
        parse_ip(&self.ip).is_some()
    }
    fn allows(&self, vlan: u16) -> bool {
        self.allowed.is_empty() || self.allowed.contains(&vlan)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub net: String,
    pub prefix: u8,
    pub via: String,
}

/// A DHCP address pool, served by a router or a server.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Pool {
    #[serde(default)]
    pub name: String,
    pub net: String,
    pub prefix: u8,
    /// First and last address to hand out. Empty means the whole subnet.
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
    #[serde(default)]
    pub gateway: String,
    #[serde(default)]
    pub dns: String,
}

/// A DNS A record on a server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsRecord {
    pub name: String,
    pub ip: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub name: String,
    #[serde(default)]
    pub ifaces: HashMap<String, Iface>,
    #[serde(default)]
    pub gw: String,
    #[serde(default)]
    pub routes: Vec<Route>,
    /// Host gets its address from DHCP.
    #[serde(default)]
    pub dhcp: bool,
    /// Host's DNS server.
    #[serde(default)]
    pub dns: String,
    /// DHCP pools this device serves (routers and servers).
    #[serde(default)]
    pub pools: Vec<Pool>,
    /// DNS records this device answers for (servers).
    #[serde(default)]
    pub records: Vec<DnsRecord>,
}

impl Device {
    pub fn new(id: &str, kind: Kind, name: &str) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            ifaces: ports(kind).into_iter().map(|p| (p, Iface::default())).collect(),
            gw: String::new(),
            routes: vec![],
            dhcp: false,
            dns: String::new(),
            pools: vec![],
            records: vec![],
        }
    }
    fn host_iface(&self) -> Iface {
        self.ifaces.get("eth0").cloned().unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct End {
    pub dev: String,
    pub port: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub a: End,
    pub b: End,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Network {
    pub devices: Vec<Device>,
    pub links: Vec<Link>,
}

/// A layer-3 hop: a router the packet entered (or the final destination), and the address it arrived on.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hop {
    pub dev: String,
    pub ip: String,
}

/// One direction of a ping: the devices it passed through, and why it stopped if it failed.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trace {
    pub ok: bool,
    pub path: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Device where the failure happened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// Layer-3 hops, for traceroute.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hops: Vec<Hop>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PingResult {
    pub ok: bool,
    pub request: Trace,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<Trace>,
    pub message: String,
    pub routers_crossed: usize,
}

/// Interface port names for each device kind. The UI uses the same names.
pub fn ports(kind: Kind) -> Vec<String> {
    match kind {
        Kind::Pc | Kind::Server => vec!["eth0".into()],
        Kind::Switch => (1..=8).map(|i| format!("p{i}")).collect(),
        Kind::Router => (0..4).map(|i| format!("g{i}")).collect(),
    }
}

/// How an interface is shown to people, matching the UI.
pub fn port_label(kind: Kind, key: &str) -> String {
    match kind {
        Kind::Router => {
            let (p, sub) = split_key(key);
            let n = p.trim_start_matches('g');
            match sub {
                Some(v) => format!("gi0/{n}.{v}"),
                None => format!("gi0/{n}"),
            }
        }
        Kind::Switch => format!("port {}", key.trim_start_matches('p')),
        _ => key.to_string(),
    }
}

/// `g0.10` -> (`g0`, Some("10")); `g0` -> (`g0`, None).
pub fn split_key(key: &str) -> (&str, Option<&str>) {
    match key.split_once('.') {
        Some((p, s)) => (p, Some(s)),
        None => (key, None),
    }
}

/// Someone who heard a frame: the device, the interface it arrived on, and the devices it crossed.
pub(crate) struct L2Hit<'a> {
    pub dev: &'a Device,
    pub iface: String,
    pub path: Vec<String>,
}

pub(crate) enum L2Miss {
    Unplugged,
    Down,
    NotFound,
}

pub struct Sim<'a> {
    net: &'a Network,
    by_id: HashMap<&'a str, &'a Device>,
}

impl<'a> Sim<'a> {
    pub fn new(net: &'a Network) -> Self {
        let by_id = net.devices.iter().map(|d| (d.id.as_str(), d)).collect();
        Self { net, by_id }
    }

    pub fn net(&self) -> &'a Network {
        self.net
    }

    pub fn dev(&self, id: &str) -> Option<&'a Device> {
        self.by_id.get(id).copied()
    }

    pub(crate) fn link_at(&self, dev: &str, port: &str) -> Option<&'a Link> {
        self.net
            .links
            .iter()
            .find(|l| (l.a.dev == dev && l.a.port == port) || (l.b.dev == dev && l.b.port == port))
    }

    pub(crate) fn other_end<'l>(l: &'l Link, dev: &str, port: &str) -> &'l End {
        if l.a.dev == dev && l.a.port == port {
            &l.b
        } else {
            &l.a
        }
    }

    /// The device on the other end of the cable in (dev, port).
    pub fn peer(&self, dev: &str, port: &str) -> Option<&'a Device> {
        self.link_at(dev, port).and_then(|l| self.dev(&Self::other_end(l, dev, port).dev))
    }

    /// Is this interface usable: cabled, and neither it nor its parent port shut down?
    pub fn iface_up(&self, d: &Device, key: &str) -> bool {
        let (port, _) = split_key(key);
        let off = |k: &str| d.ifaces.get(k).map(|f| f.shutdown).unwrap_or(true);
        !off(key) && !off(port) && self.link_at(&d.id, port).is_some()
    }

    /// Everyone on the layer-2 segment who hears a frame sent out of `key` on `dev`.
    /// A router sub-interface sends tagged frames; everything else sends untagged.
    pub(crate) fn l2_flood(&self, dev: &str, key: &str) -> Result<Vec<L2Hit<'a>>, L2Miss> {
        let d = self.dev(dev).ok_or(L2Miss::NotFound)?;
        let (port, _) = split_key(key);
        let tag = if key.contains('.') { d.ifaces.get(key).map(|f| f.vlan) } else { None };
        let start = self.link_at(dev, port).ok_or(L2Miss::Unplugged)?;
        let off = |k: &str| d.ifaces.get(k).map(|f| f.shutdown).unwrap_or(false);
        if off(key) || off(port) {
            return Err(L2Miss::Down);
        }
        let mut q = VecDeque::from([(Self::other_end(start, dev, port).clone(), tag, start.id.clone(), Vec::<String>::new())]);
        let mut seen = HashSet::new();
        let mut hits = vec![];
        while let Some((ep, tag, via_link, path)) = q.pop_front() {
            let Some(d) = self.dev(&ep.dev) else { continue };
            let pf = d.ifaces.get(&ep.port).cloned().unwrap_or_default();
            if pf.shutdown {
                continue;
            }
            match d.kind {
                Kind::Switch => {
                    // Which VLAN is this frame in, inside the switch?
                    let vlan = match (pf.mode, tag) {
                        (PortMode::Access, None) => pf.vlan,
                        (PortMode::Access, Some(_)) => continue, // tagged frame on an access port: dropped
                        (PortMode::Trunk, None) => pf.native,
                        (PortMode::Trunk, Some(v)) => v,
                    };
                    if pf.mode == PortMode::Trunk && !pf.allows(vlan) {
                        continue;
                    }
                    if !seen.insert((d.id.clone(), vlan)) {
                        continue;
                    }
                    let mut p = path.clone();
                    p.push(d.id.clone());
                    for l in self.net.links.iter().filter(|l| l.id != via_link && (l.a.dev == d.id || l.b.dev == d.id)) {
                        let mine = if l.a.dev == d.id { &l.a } else { &l.b };
                        let qf = d.ifaces.get(&mine.port).cloned().unwrap_or_default();
                        if qf.shutdown {
                            continue;
                        }
                        let out = match qf.mode {
                            PortMode::Access if qf.vlan == vlan => None,
                            PortMode::Trunk if qf.allows(vlan) => Some(if vlan == qf.native { None } else { Some(vlan) }),
                            _ => continue,
                        };
                        let out_tag = out.flatten();
                        q.push_back((Self::other_end(l, &d.id, &mine.port).clone(), out_tag, l.id.clone(), p.clone()));
                    }
                }
                Kind::Router => {
                    let key = match tag {
                        None => Some(ep.port.clone()),
                        // Tagged frame: the sub-interface on this port that uses the tag.
                        Some(v) => d
                            .ifaces
                            .iter()
                            .filter(|(k, f)| k.contains('.') && split_key(k).0 == ep.port && f.vlan == v)
                            .map(|(k, _)| k.clone())
                            .min(),
                    };
                    if let Some(k) = key.filter(|k| !off_key(d, k)) {
                        let mut p = path;
                        p.push(d.id.clone());
                        hits.push(L2Hit { dev: d, iface: k, path: p });
                    }
                }
                Kind::Pc | Kind::Server => {
                    if tag.is_none() {
                        let mut p = path;
                        p.push(d.id.clone());
                        hits.push(L2Hit { dev: d, iface: ep.port.clone(), path: p });
                    }
                }
            }
        }
        Ok(hits)
    }

    /// Walk the layer-2 segment behind `key` on `dev`, looking for whoever owns `ip`.
    pub(crate) fn l2_find(&self, dev: &str, key: &str, ip: &str) -> Result<L2Hit<'a>, L2Miss> {
        self.l2_flood(dev, key)?
            .into_iter()
            .find(|h| h.dev.ifaces.get(&h.iface).map(|f| f.has_ip() && f.ip.trim() == ip).unwrap_or(false))
            .ok_or(L2Miss::NotFound)
    }

    /// Configured router interfaces (with a valid address), physical ports then sub-interfaces.
    pub fn router_ifaces(d: &Device) -> Vec<(String, &Iface)> {
        let mut v: Vec<(String, &Iface)> = d.ifaces.iter().filter(|(_, f)| f.has_ip()).map(|(k, f)| (k.clone(), f)).collect();
        v.sort_by_key(|(k, f)| {
            let (p, sub) = split_key(k);
            (p.to_string(), sub.is_some(), f.vlan)
        });
        v
    }

    /// The interface a router would send a packet for `dst` out of, and the next hop (None when directly connected).
    pub fn egress(&self, d: &'a Device, dst: &str) -> Result<(String, Option<String>), String> {
        let ri = Self::router_ifaces(d);
        if let Some((k, _)) = ri.iter().filter(|(k, f)| self.iface_up(d, k) && same_net(&f.ip, dst, f.prefix)).max_by_key(|(_, f)| f.prefix) {
            return Ok((k.clone(), None));
        }
        let Some(rt) = d.routes.iter().filter(|r| same_net(&r.net, dst, r.prefix)).max_by_key(|r| r.prefix) else {
            return Err(format!("{} has no route to {dst}", d.name));
        };
        let via = rt.via.trim();
        match ri.iter().find(|(k, f)| self.iface_up(d, k) && same_net(&f.ip, via, f.prefix)) {
            Some((k, _)) => Ok((k.clone(), Some(via.to_string()))),
            None => Err(format!("{}: next hop {via} is not on a connected network", d.name)),
        }
    }

    /// Follow a packet from `src` toward `dst_ip`.
    pub fn route(&self, src: &str, dst_ip: &str) -> Trace {
        let fail = |path: Vec<String>, hops: Vec<Hop>, reason: String, at: &str| Trace { ok: false, path, reason: Some(reason), at: Some(at.to_string()), hops };
        let ok = |path: Vec<String>, mut hops: Vec<Hop>, dev: &str| {
            // Pinging a router's far interface: the router is the destination, not a hop on the way.
            if hops.last().is_some_and(|h| h.dev == dev) {
                hops.pop();
            }
            hops.push(Hop { dev: dev.to_string(), ip: dst_ip.to_string() });
            Trace { ok: true, path, reason: None, at: None, hops }
        };
        let Some(mut cur) = self.dev(src) else {
            return Trace { ok: false, path: vec![], reason: Some("Unknown source device".into()), at: None, hops: vec![] };
        };
        let mut path = vec![cur.id.clone()];
        let mut hops: Vec<Hop> = vec![];

        for _ in 0..16 {
            match cur.kind {
                Kind::Pc | Kind::Server => {
                    let f = cur.host_iface();
                    if !f.has_ip() {
                        let why = if cur.dhcp { "has no address yet (DHCP has not answered)" } else { "has no IP address" };
                        return fail(path, hops, format!("{} {why}", cur.name), &cur.id);
                    }
                    if f.ip.trim() == dst_ip {
                        return ok(path, hops, &cur.id);
                    }
                    let local = same_net(&f.ip, dst_ip, f.prefix);
                    let gw = cur.gw.trim();
                    if !local && parse_ip(gw).is_none() {
                        return fail(path, hops, format!("{dst_ip} is on another network and {} has no default gateway", cur.name), &cur.id);
                    }
                    let target = if local { dst_ip } else { gw };
                    match self.l2_find(&cur.id, "eth0", target) {
                        Ok(hit) if local => return ok([path, hit.path].concat(), hops, &hit.dev.id),
                        Ok(hit) => {
                            path.extend(hit.path);
                            if hit.dev.kind != Kind::Router {
                                return fail(path, hops, format!("Gateway {gw} belongs to {}, which is not a router", hit.dev.name), &hit.dev.id);
                            }
                            hops.push(Hop { dev: hit.dev.id.clone(), ip: gw.to_string() });
                            cur = hit.dev;
                        }
                        Err(L2Miss::Unplugged) => return fail(path, hops, format!("{} is not cabled", cur.name), &cur.id),
                        Err(L2Miss::Down) => return fail(path, hops, format!("{} eth0 is shut down", cur.name), &cur.id),
                        Err(L2Miss::NotFound) if local => return fail(path, hops, format!("No device with {dst_ip} on the local network (check cables and VLANs)"), &cur.id),
                        Err(L2Miss::NotFound) => return fail(path, hops, format!("Gateway {gw} is not reachable from {} (check cables and VLANs)", cur.name), &cur.id),
                    }
                }
                Kind::Router => {
                    if Self::router_ifaces(cur).iter().any(|(_, f)| f.ip.trim() == dst_ip) {
                        return ok(path, hops, &cur.id);
                    }
                    let (out, via) = match self.egress(cur, dst_ip) {
                        Ok(e) => e,
                        Err(why) => return fail(path, hops, why, &cur.id),
                    };
                    let target = via.clone().unwrap_or_else(|| dst_ip.to_string());
                    match self.l2_find(&cur.id, &out, &target) {
                        Ok(hit) if via.is_none() => return ok([path, hit.path].concat(), hops, &hit.dev.id),
                        Ok(hit) => {
                            path.extend(hit.path);
                            if hit.dev.kind != Kind::Router {
                                return fail(path, hops, format!("Next hop {target} is not a router"), &hit.dev.id);
                            }
                            hops.push(Hop { dev: hit.dev.id.clone(), ip: target.clone() });
                            cur = hit.dev;
                        }
                        Err(_) if via.is_none() => {
                            let f = &cur.ifaces[&out];
                            return fail(path, hops, format!("{}: no host {dst_ip} on {}", cur.name, net_of(&f.ip, f.prefix)), &cur.id);
                        }
                        Err(_) => return fail(path, hops, format!("{}: next hop {target} is not reachable", cur.name), &cur.id),
                    }
                }
                Kind::Switch => return fail(path, hops, "Switches cannot send pings".into(), &cur.id),
            }
        }
        let at = cur.id.clone();
        fail(path, hops, "TTL expired (routing loop?)".into(), &at)
    }

    /// Address a device sends from when talking to `dst_ip` (the reply goes back here).
    pub fn source_ip(&self, d: &'a Device, dst_ip: &str) -> String {
        if d.kind.is_host() {
            return d.host_iface().ip.trim().to_string();
        }
        let ri = Self::router_ifaces(d);
        self.egress(d, dst_ip)
            .ok()
            .and_then(|(k, _)| d.ifaces.get(&k).map(|f| f.ip.trim().to_string()))
            .or_else(|| ri.first().map(|(_, f)| f.ip.trim().to_string()))
            .unwrap_or_default()
    }

    /// A full echo request and reply.
    pub fn ping(&self, src: &str, dst_ip: &str) -> PingResult {
        let dst_ip = dst_ip.trim();
        if parse_ip(dst_ip).is_none() {
            let t = Trace { ok: false, path: vec![], reason: Some(format!("{dst_ip} is not a valid IP address")), at: None, hops: vec![] };
            return PingResult { ok: false, message: t.reason.clone().unwrap(), request: t, reply: None, routers_crossed: 0 };
        }
        let request = self.route(src, dst_ip);
        if !request.ok {
            let message = request.reason.clone().unwrap_or_default();
            return PingResult { ok: false, request, reply: None, message, routers_crossed: 0 };
        }
        let src_dev = self.dev(src).expect("route succeeded so source exists");
        let target = self.dev(request.path.last().unwrap()).unwrap();
        let reply = self.route(&target.id, &self.source_ip(src_dev, dst_ip));
        let routers_crossed = request.hops.len().saturating_sub(1);
        let ok = reply.ok;
        let message = if ok {
            format!("Reply from {dst_ip} ({})", target.name)
        } else {
            format!("Request timed out. Reply from {} failed: {}", target.name, reply.reason.clone().unwrap_or_default())
        };
        PingResult { ok, request, reply: Some(reply), message, routers_crossed }
    }
}

fn off_key(d: &Device, key: &str) -> bool {
    d.ifaces.get(key).map(|f| f.shutdown).unwrap_or(true)
}

/// Convenience entry point used by the desktop app and the WebAssembly build.
pub fn ping(net: &Network, src: &str, dst_ip: &str) -> PingResult {
    Sim::new(net).ping(src, dst_ip)
}

/// A ping plus hop-by-hop events, for the step-through animation.
pub fn walkthrough(net: &Network, src: &str, dst_ip: &str) -> hops::Walkthrough {
    Sim::new(net).walkthrough(src, dst_ip)
}

/// Check lab goals against the current network.
pub fn check_goals(net: &Network, goals: &[lab::Goal]) -> Vec<lab::GoalResult> {
    lab::check_goals(net, goals)
}

/// Run one terminal command on a device.
pub fn run_command(net: &Network, dev: &str, line: &str) -> cli::Output {
    cli::run(net, dev, line)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod lab_tests;
#[cfg(test)]
mod hops_tests;
#[cfg(test)]
mod services_tests;

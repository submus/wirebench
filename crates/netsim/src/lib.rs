//! Wirebench simulation engine.
//!
//! The UI sends the whole network as JSON; the engine works out where a packet
//! goes, hop by hop, and why it stops if it fails. It is deliberately simple:
//! layer 2 is a flood through switches, layer 3 is connected networks plus
//! static routes on routers, and every PC has one interface and a gateway.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

pub mod hops;
pub mod ip;
pub mod lab;
use ip::{net_of, parse_ip, same_net};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Pc,
    Switch,
    Router,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Iface {
    #[serde(default)]
    pub ip: String,
    #[serde(default = "default_prefix")]
    pub prefix: u8,
}
fn default_prefix() -> u8 {
    24
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub net: String,
    pub prefix: u8,
    pub via: String,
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
        Kind::Pc => vec!["eth0".into()],
        Kind::Switch => (1..=8).map(|i| format!("p{i}")).collect(),
        Kind::Router => (0..4).map(|i| format!("g{i}")).collect(),
    }
}

struct L2Hit<'a> {
    dev: &'a Device,
    path: Vec<String>,
}

enum L2Miss {
    Unplugged,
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

    fn dev(&self, id: &str) -> Option<&'a Device> {
        self.by_id.get(id).copied()
    }

    fn link_at(&self, dev: &str, port: &str) -> Option<&'a Link> {
        self.net
            .links
            .iter()
            .find(|l| (l.a.dev == dev && l.a.port == port) || (l.b.dev == dev && l.b.port == port))
    }

    fn other_end<'l>(l: &'l Link, dev: &str, port: &str) -> &'l End {
        if l.a.dev == dev && l.a.port == port {
            &l.b
        } else {
            &l.a
        }
    }

    /// Walk the layer-2 segment behind (dev, port) through switches, looking for whoever owns `ip`.
    fn l2_find(&self, dev: &str, port: &str, ip: &str) -> Result<L2Hit<'a>, L2Miss> {
        let start = self.link_at(dev, port).ok_or(L2Miss::Unplugged)?;
        let mut q = VecDeque::from([(Self::other_end(start, dev, port).clone(), start.id.clone(), Vec::<String>::new())]);
        let mut seen = HashSet::new();
        while let Some((ep, via_link, path)) = q.pop_front() {
            let Some(d) = self.dev(&ep.dev) else { continue };
            match d.kind {
                Kind::Switch => {
                    if !seen.insert(d.id.clone()) {
                        continue;
                    }
                    for l in self.net.links.iter().filter(|l| l.id != via_link && (l.a.dev == d.id || l.b.dev == d.id)) {
                        let mine = if l.a.dev == d.id { &l.a } else { &l.b };
                        let mut p = path.clone();
                        p.push(d.id.clone());
                        q.push_back((Self::other_end(l, &d.id, &mine.port).clone(), l.id.clone(), p));
                    }
                }
                _ => {
                    if d.ifaces.get(&ep.port).map(|f| f.ip.trim() == ip).unwrap_or(false) {
                        let mut p = path;
                        p.push(d.id.clone());
                        return Ok(L2Hit { dev: d, path: p });
                    }
                }
            }
        }
        Err(L2Miss::NotFound)
    }

    /// Configured, valid router interfaces, in port order.
    fn router_ports(d: &Device) -> Vec<(String, &Iface)> {
        ports(Kind::Router)
            .into_iter()
            .filter_map(|p| d.ifaces.get(&p).filter(|f| parse_ip(&f.ip).is_some()).map(|f| (p, f)))
            .collect()
    }

    /// Follow a packet from `src` toward `dst_ip`.
    pub fn route(&self, src: &str, dst_ip: &str) -> Trace {
        let Some(mut cur) = self.dev(src) else {
            return Trace { ok: false, path: vec![], reason: Some("Unknown source device".into()), at: None };
        };
        let mut path = vec![cur.id.clone()];
        let fail = |path: Vec<String>, reason: String, at: &str| Trace { ok: false, path, reason: Some(reason), at: Some(at.to_string()) };
        let ok = |path: Vec<String>| Trace { ok: true, path, reason: None, at: None };

        for _ in 0..16 {
            match cur.kind {
                Kind::Pc => {
                    let f = cur.ifaces.get("eth0").cloned().unwrap_or_default();
                    if parse_ip(&f.ip).is_none() {
                        return fail(path, format!("{} has no IP address", cur.name), &cur.id);
                    }
                    if f.ip.trim() == dst_ip {
                        return ok(path);
                    }
                    if same_net(&f.ip, dst_ip, f.prefix) {
                        return match self.l2_find(&cur.id, "eth0", dst_ip) {
                            Ok(hit) => ok([path, hit.path].concat()),
                            Err(L2Miss::Unplugged) => fail(path, format!("{} is not cabled", cur.name), &cur.id),
                            Err(L2Miss::NotFound) => fail(path, format!("No device with {dst_ip} on the local network"), &cur.id),
                        };
                    }
                    let gw = cur.gw.trim();
                    if parse_ip(gw).is_none() {
                        return fail(path, format!("{dst_ip} is on another network and {} has no default gateway", cur.name), &cur.id);
                    }
                    match self.l2_find(&cur.id, "eth0", gw) {
                        Ok(hit) => {
                            path.extend(hit.path);
                            if hit.dev.kind != Kind::Router {
                                return fail(path, format!("Gateway {gw} belongs to {}, which is not a router", hit.dev.name), &hit.dev.id);
                            }
                            cur = hit.dev;
                        }
                        Err(L2Miss::Unplugged) => return fail(path, format!("{} is not cabled", cur.name), &cur.id),
                        Err(L2Miss::NotFound) => return fail(path, format!("Gateway {gw} is not reachable from {}", cur.name), &cur.id),
                    }
                }
                Kind::Router => {
                    let rp = Self::router_ports(cur);
                    if rp.iter().any(|(_, f)| f.ip.trim() == dst_ip) {
                        return ok(path);
                    }
                    let up = |p: &str| self.link_at(&cur.id, p).is_some();
                    if let Some((port, f)) = rp.iter().find(|(p, f)| up(p) && same_net(&f.ip, dst_ip, f.prefix)) {
                        return match self.l2_find(&cur.id, port, dst_ip) {
                            Ok(hit) => ok([path, hit.path].concat()),
                            Err(_) => fail(path, format!("{}: no host {dst_ip} on {}", cur.name, net_of(dst_ip, f.prefix)), &cur.id),
                        };
                    }
                    // Static routes, longest prefix wins.
                    let Some(rt) = cur.routes.iter().filter(|r| same_net(&r.net, dst_ip, r.prefix)).max_by_key(|r| r.prefix) else {
                        return fail(path, format!("{} has no route to {dst_ip}", cur.name), &cur.id);
                    };
                    let Some((out, _)) = rp.iter().find(|(p, f)| up(p) && same_net(&f.ip, &rt.via, f.prefix)) else {
                        return fail(path, format!("{}: next hop {} is not on a connected network", cur.name, rt.via), &cur.id);
                    };
                    match self.l2_find(&cur.id, out, rt.via.trim()) {
                        Ok(hit) => {
                            path.extend(hit.path);
                            if hit.dev.kind != Kind::Router {
                                return fail(path, format!("Next hop {} is not a router", rt.via), &hit.dev.id);
                            }
                            cur = hit.dev;
                        }
                        Err(_) => return fail(path, format!("{}: next hop {} is not reachable", cur.name, rt.via), &cur.id),
                    }
                }
                Kind::Switch => return fail(path, "Switches cannot send pings".into(), &cur.id),
            }
        }
        let at = cur.id.clone();
        fail(path, "TTL expired (routing loop?)".into(), &at)
    }

    /// Address the reply should go back to.
    fn source_ip(&self, d: &Device, dst_ip: &str) -> String {
        match d.kind {
            Kind::Pc => d.ifaces.get("eth0").map(|f| f.ip.trim().to_string()).unwrap_or_default(),
            _ => {
                let rp = Self::router_ports(d);
                rp.iter()
                    .find(|(_, f)| same_net(&f.ip, dst_ip, f.prefix))
                    .or(rp.first())
                    .map(|(_, f)| f.ip.trim().to_string())
                    .unwrap_or_default()
            }
        }
    }

    /// A full echo request and reply.
    pub fn ping(&self, src: &str, dst_ip: &str) -> PingResult {
        let dst_ip = dst_ip.trim();
        if parse_ip(dst_ip).is_none() {
            let t = Trace { ok: false, path: vec![], reason: Some(format!("{dst_ip} is not a valid IP address")), at: None };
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
        let routers_crossed = request.path.iter().skip(1).filter(|id| self.dev(id).map(|d| d.kind == Kind::Router).unwrap_or(false)).count()
            .saturating_sub(usize::from(target.kind == Kind::Router));
        let ok = reply.ok;
        let message = if ok {
            format!("Reply from {dst_ip} ({})", target.name)
        } else {
            format!("Request timed out. Reply from {} failed: {}", target.name, reply.reason.clone().unwrap_or_default())
        };
        PingResult { ok, request, reply: Some(reply), message, routers_crossed }
    }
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

#[cfg(test)]
mod tests;
#[cfg(test)]
mod lab_tests;
#[cfg(test)]
mod hops_tests;

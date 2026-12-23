//! Hop-by-hop walkthrough of a ping, for the step-through animation.
//!
//! `Sim::route` answers "where does the packet go"; this module turns that path
//! into one event per device, with the cable it leaves on, the ports, the TTL,
//! and a plain-English line about why the device did what it did.

use serde::Serialize;

use crate::ip::{net_of, parse_ip, same_net};
use crate::{port_label, Device, Kind, Link, PortMode, PingResult, Sim, Trace};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Request,
    Reply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// The packet is created and leaves its first device.
    Send,
    /// A switch passes the frame on (layer 2).
    Forward,
    /// A router picks an exit and lowers the TTL (layer 3).
    Route,
    /// The packet reached the device that owns the destination address.
    Deliver,
    /// The packet could not go any further.
    Drop,
}

/// One step of the walkthrough. When `to` is set the packet travels along `link` to `to`.
/// (Not to be confused with [`crate::Hop`], the layer-3 hops traceroute prints.)
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub phase: Phase,
    pub action: Action,
    /// Device doing the work in this step.
    pub at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out_port: Option<String>,
    pub src_ip: String,
    pub dst_ip: String,
    pub ttl: u8,
    /// 2 for switching, 3 for anything that looks at IP addresses.
    pub layer: u8,
    /// VLAN of the frame inside a switch, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vlan: Option<u16>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Walkthrough {
    pub result: PingResult,
    pub steps: Vec<Step>,
}

pub const START_TTL: u8 = 64;

impl<'a> Sim<'a> {
    /// Why a router sends `dst` where it does, in a few words, and the interface it leaves on.
    fn route_reason(&self, d: &'a Device, dst: &str) -> (String, Option<String>) {
        match self.egress(d, dst) {
            Ok((k, None)) => {
                let f = &d.ifaces[&k];
                (format!("{dst} is on its connected network {}", net_of(&f.ip, f.prefix)), Some(k))
            }
            Ok((k, Some(via))) => {
                let r = d.routes.iter().filter(|r| same_net(&r.net, dst, r.prefix)).max_by_key(|r| r.prefix);
                let why = match r {
                    Some(r) if r.prefix == 0 => format!("no closer match, so it uses the default route via {via}"),
                    Some(r) => format!("{dst} matches the static route {} via {via}", net_of(&r.net, r.prefix)),
                    None => format!("it sends it on to {via}"),
                };
                (why, Some(k))
            }
            Err(e) => (e, None),
        }
    }

    fn walk(&self, t: &Trace, phase: Phase, src_ip: &str, dst_ip: &str, out: &mut Vec<Step>) {
        let what = match phase {
            Phase::Request => "echo request",
            Phase::Reply => "echo reply",
        };
        // The cable crossed after each device on the path.
        let links: Vec<&String> = t.legs.iter().flat_map(|l| &l.links).collect();
        let mut ttl = START_TTL;
        let mut in_port: Option<String> = None;
        // 802.1Q tag on the cable the frame is on now (None = untagged).
        let mut tag: Option<u16> = None;
        for (i, id) in t.path.iter().enumerate() {
            let Some(d) = self.dev(id) else { return };
            let step = |action, to: Option<&String>, link: Option<&Link>, out_port: Option<String>, ttl, layer, vlan, summary| Step {
                phase,
                action,
                at: id.clone(),
                to: to.cloned(),
                link: link.map(|l| l.id.clone()),
                in_port: in_port.clone(),
                out_port,
                src_ip: src_ip.to_string(),
                dst_ip: dst_ip.to_string(),
                ttl,
                layer,
                vlan,
                summary,
            };

            let Some(next) = t.path.get(i + 1) else {
                // Last device: delivered or dropped here.
                let s = if t.ok {
                    let s = match (phase, d.kind) {
                        (Phase::Request, Kind::Router) => format!("{} owns {dst_ip}, so it takes the {what} and answers it.", d.name),
                        (Phase::Request, _) => format!("{} sees its own address {dst_ip} and answers the {what}.", d.name),
                        (Phase::Reply, _) => format!("{} gets the {what} from {src_ip}. The ping worked.", d.name),
                    };
                    step(Action::Deliver, None, None, None, ttl, 3, None, s)
                } else {
                    let why = t.reason.clone().unwrap_or_else(|| "unknown reason".into());
                    step(Action::Drop, None, None, None, ttl, 3, None, format!("Dropped at {}: {why}.", d.name))
                };
                out.push(s);
                return;
            };

            let link = links.get(i).and_then(|l| self.net.links.iter().find(|x| x.id == **l));
            let (mine, theirs) = match link {
                Some(l) if l.a.dev == *id => (Some(l.a.port.clone()), Some(l.b.port.clone())),
                Some(l) => (Some(l.b.port.clone()), Some(l.a.port.clone())),
                None => (None, None),
            };
            let label = |k: Option<&str>| k.map(|k| port_label(d.kind, k)).unwrap_or_else(|| "?".into());
            let s = match (i, d.kind) {
                (0, k) if k.is_host() => {
                    let f = d.ifaces.get("eth0").cloned().unwrap_or_default();
                    let out_lbl = label(mine.as_deref());
                    let s = if same_net(&f.ip, dst_ip, f.prefix) {
                        format!("{} builds an {what} for {dst_ip}. Same network, so it goes straight out {out_lbl}.", d.name)
                    } else {
                        format!(
                            "{} builds an {what} for {dst_ip}. That is another network, so it goes to the gateway {} out {out_lbl}.",
                            d.name,
                            d.gw.trim()
                        )
                    };
                    tag = None;
                    step(Action::Send, Some(next), link, mine, ttl, 3, None, s)
                }
                (_, Kind::Switch) => {
                    let pf = |p: &Option<String>| p.as_deref().and_then(|p| d.ifaces.get(p)).cloned().unwrap_or_default();
                    let (inf, outf) = (pf(&in_port), pf(&mine));
                    let vlan = match inf.mode {
                        PortMode::Access => inf.vlan,
                        PortMode::Trunk => tag.unwrap_or(inf.native),
                    };
                    tag = (outf.mode == PortMode::Trunk && vlan != outf.native).then_some(vlan);
                    let describe = |p: &Option<String>, f: &crate::Iface, tagged: bool| {
                        let l = label(p.as_deref());
                        match (f.mode, tagged) {
                            (PortMode::Trunk, true) => format!("{l} (trunk, tagged {vlan})"),
                            (PortMode::Trunk, false) => format!("{l} (trunk, untagged)"),
                            _ => l,
                        }
                    };
                    let vlans_matter = vlan != 1 || inf.mode == PortMode::Trunk || outf.mode == PortMode::Trunk;
                    let in_tagged = inf.mode == PortMode::Trunk && vlan != inf.native;
                    let s = if vlans_matter {
                        format!(
                            "{} passes the frame in VLAN {vlan} from {} out {}. Switches do not look at IP addresses.",
                            d.name,
                            describe(&in_port, &inf, in_tagged),
                            describe(&mine, &outf, tag.is_some())
                        )
                    } else {
                        format!("{} passes the frame from {} out {}. Switches do not look at IP addresses.", d.name, label(in_port.as_deref()), label(mine.as_deref()))
                    };
                    step(Action::Forward, Some(next), link, mine, ttl, 2, Some(vlan), s)
                }
                (i, _) => {
                    let (why, iface) = self.route_reason(d, dst_ip);
                    tag = iface.as_deref().filter(|k| k.contains('.')).and_then(|k| d.ifaces.get(k)).map(|f| f.vlan);
                    let out_lbl = label(iface.as_deref().or(mine.as_deref()));
                    let shown = iface.clone().or(mine);
                    if i == 0 {
                        let s = format!("{} builds an {what} for {dst_ip}: {why}, so out {out_lbl}.", d.name);
                        step(Action::Send, Some(next), link, shown, ttl, 3, None, s)
                    } else {
                        let before = ttl;
                        ttl = ttl.saturating_sub(1);
                        let s = format!("{} routes it: {why}, so out {out_lbl}. TTL {before} → {ttl}.", d.name);
                        step(Action::Route, Some(next), link, shown, ttl, 3, None, s)
                    }
                }
            };
            out.push(s);
            in_port = theirs;
        }
    }

    /// A ping plus the step-by-step events for animating it.
    pub fn walkthrough(&self, src: &str, dst_ip: &str) -> Walkthrough {
        let dst_ip = dst_ip.trim();
        let result = self.ping(src, dst_ip);
        let mut steps = Vec::new();
        if parse_ip(dst_ip).is_none() {
            return Walkthrough { result, steps };
        }
        let src_ip = self.dev(src).map(|d| self.source_ip(d, dst_ip)).unwrap_or_default();
        self.walk(&result.request, Phase::Request, &src_ip, dst_ip, &mut steps);
        if let Some(reply) = &result.reply {
            self.walk(reply, Phase::Reply, dst_ip, &src_ip, &mut steps);
        }
        Walkthrough { result, steps }
    }
}

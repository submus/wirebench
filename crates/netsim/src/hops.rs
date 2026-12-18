//! Hop-by-hop walkthrough of a ping, for the step-through animation.
//!
//! `Sim::route` answers "where does the packet go"; this module turns that path
//! into one event per device, with the cable it leaves on, the ports, the TTL,
//! and a plain-English line about why the device did what it did.

use serde::Serialize;

use crate::ip::{net_of, parse_ip, same_net};
use crate::{Kind, Link, PingResult, Sim, Trace};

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
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hop {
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
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Walkthrough {
    pub result: PingResult,
    pub hops: Vec<Hop>,
}

pub const START_TTL: u8 = 64;

/// Port names as the UI shows them (keep in step with `TYPES[..].portLabel` in src/lib/devices.ts).
fn port_label(kind: Kind, port: &str) -> String {
    match kind {
        Kind::Pc => port.to_string(),
        Kind::Switch => format!("port {}", port.trim_start_matches('p')),
        Kind::Router => format!("gi0/{}", port.trim_start_matches('g')),
    }
}

impl<'a> Sim<'a> {
    fn link_between(&self, a: &str, b: &str) -> Option<&'a Link> {
        self.net.links.iter().find(|l| (l.a.dev == a && l.b.dev == b) || (l.a.dev == b && l.b.dev == a))
    }

    /// Why a router sends `dst` where it does, in a few words.
    fn route_reason(&self, d: &crate::Device, dst: &str) -> String {
        let rp = Self::router_ports(d);
        if let Some((_, f)) = rp.iter().find(|(p, f)| self.link_at(&d.id, p).is_some() && same_net(&f.ip, dst, f.prefix)) {
            return format!("{dst} is on its connected network {}", net_of(&f.ip, f.prefix));
        }
        match d.routes.iter().filter(|r| same_net(&r.net, dst, r.prefix)).max_by_key(|r| r.prefix) {
            Some(r) if r.prefix == 0 => format!("no closer match, so it uses the default route via {}", r.via.trim()),
            Some(r) => format!("{dst} matches the static route {} via {}", net_of(&r.net, r.prefix), r.via.trim()),
            None => format!("it has a route to {dst}"),
        }
    }

    fn walk(&self, t: &Trace, phase: Phase, src_ip: &str, dst_ip: &str, out: &mut Vec<Hop>) {
        let what = match phase {
            Phase::Request => "echo request",
            Phase::Reply => "echo reply",
        };
        let mut ttl = START_TTL;
        let mut in_port: Option<String> = None;
        for (i, id) in t.path.iter().enumerate() {
            let Some(d) = self.dev(id) else { return };
            let hop = |action, to: Option<&String>, link: Option<&Link>, out_port: Option<String>, ttl, layer, summary| Hop {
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
                summary,
            };

            let Some(next) = t.path.get(i + 1) else {
                // Last device: delivered or dropped here.
                let h = if t.ok {
                    let s = match (phase, d.kind) {
                        (Phase::Request, Kind::Router) => format!("{} owns {dst_ip}, so it takes the {what} and answers it.", d.name),
                        (Phase::Request, _) => format!("{} sees its own address {dst_ip} and answers the {what}.", d.name),
                        (Phase::Reply, _) => format!("{} gets the {what} from {src_ip}. The ping worked.", d.name),
                    };
                    hop(Action::Deliver, None, None, None, ttl, 3, s)
                } else {
                    let why = t.reason.clone().unwrap_or_else(|| "unknown reason".into());
                    hop(Action::Drop, None, None, None, ttl, 3, format!("Dropped at {}: {why}.", d.name))
                };
                out.push(h);
                return;
            };

            let link = self.link_between(id, next);
            let (mine, theirs) = match link {
                Some(l) if l.a.dev == *id => (Some(l.a.port.clone()), Some(l.b.port.clone())),
                Some(l) => (Some(l.b.port.clone()), Some(l.a.port.clone())),
                None => (None, None),
            };
            let out_lbl = mine.as_deref().map(|p| port_label(d.kind, p)).unwrap_or_else(|| "?".into());
            let h = match (i, d.kind) {
                (0, Kind::Pc) => {
                    let f = d.ifaces.get("eth0").cloned().unwrap_or_default();
                    let s = if same_net(&f.ip, dst_ip, f.prefix) {
                        format!("{} builds an {what} for {dst_ip}. Same network, so it goes straight out {out_lbl}.", d.name)
                    } else {
                        format!(
                            "{} builds an {what} for {dst_ip}. That is another network, so it goes to the gateway {} out {out_lbl}.",
                            d.name,
                            d.gw.trim()
                        )
                    };
                    hop(Action::Send, Some(next), link, mine, ttl, 3, s)
                }
                (0, _) => {
                    let s = format!("{} builds an {what} for {dst_ip}: {}, so out {out_lbl}.", d.name, self.route_reason(d, dst_ip));
                    hop(Action::Send, Some(next), link, mine, ttl, 3, s)
                }
                (_, Kind::Switch) => {
                    let from = in_port.as_deref().map(|p| port_label(Kind::Switch, p)).unwrap_or_else(|| "?".into());
                    let s = format!("{} passes the frame from {from} out {out_lbl}. Switches do not look at IP addresses.", d.name);
                    hop(Action::Forward, Some(next), link, mine, ttl, 2, s)
                }
                (_, _) => {
                    let before = ttl;
                    ttl = ttl.saturating_sub(1);
                    let s = format!("{} routes it: {}, so out {out_lbl}. TTL {before} → {ttl}.", d.name, self.route_reason(d, dst_ip));
                    hop(Action::Route, Some(next), link, mine, ttl, 3, s)
                }
            };
            out.push(h);
            in_port = theirs;
        }
    }

    /// A ping plus the step-by-step events for animating it.
    pub fn walkthrough(&self, src: &str, dst_ip: &str) -> Walkthrough {
        let dst_ip = dst_ip.trim();
        let result = self.ping(src, dst_ip);
        let mut hops = Vec::new();
        if parse_ip(dst_ip).is_none() {
            return Walkthrough { result, hops };
        }
        let src_ip = self.dev(src).map(|d| self.source_ip(d, dst_ip)).unwrap_or_default();
        self.walk(&result.request, Phase::Request, &src_ip, dst_ip, &mut hops);
        if let Some(reply) = &result.reply {
            self.walk(reply, Phase::Reply, dst_ip, &src_ip, &mut hops);
        }
        Walkthrough { result, hops }
    }
}

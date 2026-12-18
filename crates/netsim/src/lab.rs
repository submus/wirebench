//! Lab goals: checkable outcomes for guided exercises.
//!
//! A lab file bundles a starting network, instructions and a list of goals.
//! The UI sends the learner's current network plus the goals; this module says
//! which goals are met and, for the ones that are not, a short hint why.
//! Goals name devices by their display name so lab authors can write them by hand.

use crate::ip::parse_ip;
use crate::{Device, Network, Sim};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Check {
    /// A full ping (request and reply) from `from` to `to` must succeed,
    /// or must fail when `expect` is false (for "keep the guest PC isolated" style goals).
    Ping {
        from: String,
        to: String,
        #[serde(default = "yes")]
        expect: bool,
    },
    /// Two devices must be cabled directly to each other.
    Cable { a: String, b: String },
    /// An interface must have this address (and prefix, when given).
    /// `port` defaults to `eth0`, so PCs only need `device` and `ip`.
    Address {
        device: String,
        #[serde(default = "eth0")]
        port: String,
        ip: String,
        #[serde(default)]
        prefix: Option<u8>,
    },
    /// A PC's default gateway must be this address.
    Gateway { device: String, ip: String },
    /// A host must use DHCP and hold an address a DHCP server would give it,
    /// inside `subnet` (like `192.168.20.0/24`) when given.
    Dhcp {
        device: String,
        #[serde(default)]
        subnet: Option<String>,
    },
    /// `from` must be able to look up `name` through DNS (and get `ip`, when given).
    Resolve {
        from: String,
        name: String,
        #[serde(default)]
        ip: Option<String>,
    },
}
fn yes() -> bool {
    true
}
fn eth0() -> String {
    "eth0".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goal {
    pub id: String,
    /// What the learner sees, e.g. "PC-A can reach the web server".
    pub text: String,
    #[serde(flatten)]
    pub check: Check,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct GoalResult {
    pub id: String,
    pub ok: bool,
    /// Why it is not met yet. Phrased as a symptom, not the fix, so it does not give the answer away.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

fn by_name<'a>(net: &'a Network, name: &str) -> Option<&'a Device> {
    let n = name.trim();
    net.devices.iter().find(|d| d.name.trim().eq_ignore_ascii_case(n))
}

/// Check every goal against the current network.
pub fn check_goals(net: &Network, goals: &[Goal]) -> Vec<GoalResult> {
    let sim = Sim::new(net);
    goals
        .iter()
        .map(|g| {
            let res: Result<(), String> = match &g.check {
                Check::Ping { from, to, expect } => match by_name(net, from) {
                    None => Err(format!("There is no device named {from}")),
                    Some(src) => {
                        let r = sim.ping(&src.id, to);
                        match (r.ok, *expect) {
                            (true, true) | (false, false) => Ok(()),
                            (false, true) => Err(format!("Ping from {from} to {} fails", to.trim())),
                            (true, false) => Err(format!("{from} can still reach {}", to.trim())),
                        }
                    }
                },
                Check::Cable { a, b } => match (by_name(net, a), by_name(net, b)) {
                    (Some(da), Some(db)) => {
                        let linked = net.links.iter().any(|l| (l.a.dev == da.id && l.b.dev == db.id) || (l.a.dev == db.id && l.b.dev == da.id));
                        if linked { Ok(()) } else { Err(format!("{a} and {b} are not cabled together")) }
                    }
                    _ => Err(format!("Both {a} and {b} must exist")),
                },
                Check::Address { device, port, ip, prefix } => match by_name(net, device) {
                    None => Err(format!("There is no device named {device}")),
                    Some(d) => {
                        let f = d.ifaces.get(port);
                        let ip_ok = f.map(|f| parse_ip(&f.ip).is_some() && parse_ip(&f.ip) == parse_ip(ip)).unwrap_or(false);
                        let pf_ok = prefix.map(|p| f.map(|f| f.prefix == p).unwrap_or(false)).unwrap_or(true);
                        if ip_ok && pf_ok { Ok(()) } else { Err(format!("{device} {port} does not have the expected address yet")) }
                    }
                },
                Check::Gateway { device, ip } => match by_name(net, device) {
                    None => Err(format!("There is no device named {device}")),
                    Some(d) if parse_ip(&d.gw).is_some() && parse_ip(&d.gw) == parse_ip(ip) => Ok(()),
                    Some(_) => Err(format!("{device}'s gateway is not the expected address yet")),
                },
                Check::Dhcp { device, subnet } => match by_name(net, device) {
                    None => Err(format!("There is no device named {device}")),
                    Some(d) if !d.dhcp => Err(format!("{device} uses a static address")),
                    Some(d) => {
                        let r = crate::dhcp::request(&sim, &d.id);
                        let have = d.ifaces.get("eth0").map(|f| f.ip.trim().to_string()).unwrap_or_default();
                        let in_subnet = |ip: &str| match subnet.as_deref().and_then(|s| s.split_once('/')) {
                            Some((net, pf)) => pf.parse().map(|p| crate::ip::same_net(net, ip, p)).unwrap_or(false),
                            None => true,
                        };
                        match r.lease {
                            Some(l) if l.ip == have && in_subnet(&have) => Ok(()),
                            Some(l) if l.ip == have => Err(format!("{device} got an address on the wrong network")),
                            Some(_) => Err(format!("{device} has not renewed its DHCP address")),
                            None => Err(format!("{device} gets no DHCP answer")),
                        }
                    }
                },
                Check::Resolve { from, name, ip } => match by_name(net, from) {
                    None => Err(format!("There is no device named {from}")),
                    Some(d) => {
                        let r = crate::dns::resolve(&sim, &d.id, name);
                        match (&r.ip, ip) {
                            (None, _) => Err(format!("{from} cannot look up {name}")),
                            (Some(got), Some(want)) if parse_ip(got) != parse_ip(want) => Err(format!("{name} does not resolve to the expected address")),
                            _ => Ok(()),
                        }
                    }
                },
            };
            GoalResult { id: g.id.clone(), ok: res.is_ok(), detail: res.err() }
        })
        .collect()
}

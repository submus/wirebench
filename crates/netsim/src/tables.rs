//! ARP and MAC address tables that fill up as traffic flows, like on real gear.
//!
//! The engine keeps nothing between calls: the UI passes the tables in with each
//! command or ping and stores what comes back. Entries do not age by time. Instead,
//! an entry goes away as soon as the network changes so that it is no longer true.

use crate::{split_key, Device, L2Hit, Leg, PingResult, Sim, Trace, Visit};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArpEntry {
    pub ip: String,
    pub mac: String,
    /// The interface the neighbour was heard on.
    pub iface: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacEntry {
    pub mac: String,
    pub vlan: u16,
    pub port: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tables {
    /// Hosts and routers, by device id.
    #[serde(default)]
    pub arp: BTreeMap<String, Vec<ArpEntry>>,
    /// Switches, by device id.
    #[serde(default)]
    pub mac: BTreeMap<String, Vec<MacEntry>>,
}

/// The hardware address of a port. It is worked out from the device id, so it stays the
/// same across saves and a pasted copy gets its own. Sub-interfaces share their port's address.
pub fn mac_of(dev: &str, key: &str) -> String {
    // FNV-1a
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in dev.bytes().chain([b'/']).chain(split_key(key).0.bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let b = h.to_be_bytes();
    // 02 marks a locally administered address, so it never matches a real vendor's.
    format!("02:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}", b[0] ^ b[5], b[1] ^ b[6], b[2] ^ b[7], b[3], b[4])
}

/// The device and port that own a hardware address.
pub fn owner<'a>(sim: &Sim<'a>, mac: &str) -> Option<&'a Device> {
    sim.net().devices.iter().find(|d| d.ifaces.keys().any(|k| mac_of(&d.id, k) == mac))
}

impl Tables {
    fn learn_mac(&mut self, sw: &str, vlan: u16, port: &str, mac: &str) {
        let t = self.mac.entry(sw.into()).or_default();
        t.retain(|e| !(e.mac == mac && e.vlan == vlan));
        t.push(MacEntry { mac: mac.into(), vlan, port: port.into() });
    }

    fn learn_arp(&mut self, dev: &str, ip: &str, mac: &str, iface: &str) {
        if ip.is_empty() {
            return;
        }
        let t = self.arp.entry(dev.into()).or_default();
        t.retain(|e| e.ip != ip);
        t.push(ArpEntry { ip: ip.into(), mac: mac.into(), iface: iface.into() });
    }

    /// `mac` sent a frame that went through these switches.
    fn seen_from(&mut self, visits: &[Visit], mac: &str) {
        for v in visits {
            self.learn_mac(&v.sw, v.vlan, &v.port, mac);
        }
    }

    /// `mac`, at the far end of `links`, sent a frame back: each switch hears it on the port it sent out of.
    fn seen_coming_back(&mut self, sim: &Sim, switches: &[Visit], links: &[String], mac: &str) {
        for (v, link) in switches.iter().zip(links.iter().skip(1)) {
            let Some(l) = sim.net().links.iter().find(|l| l.id == *link) else { continue };
            let end = if l.a.dev == v.sw { &l.a } else { &l.b };
            self.learn_mac(&v.sw, v.vlan, &end.port, mac);
        }
    }

    fn observe_leg(&mut self, sim: &Sim, leg: &Leg) {
        let mine = mac_of(&leg.from, &leg.iface);
        let known = self.arp.get(&leg.from).is_some_and(|t| t.iter().any(|e| e.ip == leg.target && e.iface == leg.iface));
        if known {
            // No need to ask: the packet goes straight to its next stop.
            self.seen_from(&leg.switches, &mine);
        } else if let Ok(f) = sim.l2_flood(&leg.from, &leg.iface) {
            // "Who has this address?" is a broadcast, so every switch in the VLAN hears it.
            self.seen_from(&f.visits, &mine);
        }
        let Some((dev, iface)) = &leg.hit else { return };
        let theirs = mac_of(dev, iface);
        if !known {
            let my_ip = sim.dev(&leg.from).and_then(|d| d.ifaces.get(&leg.iface)).map(|f| f.ip.trim().to_string()).unwrap_or_default();
            self.learn_arp(&leg.from, &leg.target, &theirs, &leg.iface);
            self.learn_arp(dev, &my_ip, &mine, iface);
            self.seen_coming_back(sim, &leg.switches, &leg.links, &theirs);
        }
    }

    pub(crate) fn observe(&mut self, sim: &Sim, t: &Trace) {
        for leg in &t.legs {
            self.observe_leg(sim, leg);
        }
    }

    pub fn observe_ping(&mut self, sim: &Sim, r: &PingResult) {
        self.observe(sim, &r.request);
        if let Some(reply) = &r.reply {
            self.observe(sim, reply);
        }
    }

    /// A DHCP request: a broadcast from the client, and an answer from `hit` if there was one.
    pub(crate) fn observe_broadcast(&mut self, sim: &Sim, client: &str, hit: Option<&L2Hit>) {
        if let Ok(f) = sim.l2_flood(client, "eth0") {
            self.seen_from(&f.visits, &mac_of(client, "eth0"));
        }
        if let Some(h) = hit {
            self.seen_coming_back(sim, &h.switches, &h.links, &mac_of(&h.dev.id, &h.iface));
        }
    }

    /// Drop every entry the current network no longer agrees with.
    pub fn prune(&mut self, sim: &Sim) {
        for (id, t) in &mut self.arp {
            t.retain(|e| sim.l2_find(id, &e.iface, &e.ip).is_ok_and(|h| mac_of(&h.dev.id, &h.iface) == e.mac));
        }
        self.arp.retain(|_, t| !t.is_empty());
        if self.mac.is_empty() {
            return;
        }
        // Where each address would be heard right now.
        let mut now: HashSet<(Visit, String)> = HashSet::new();
        for d in sim.net().devices.iter().filter(|d| d.kind != crate::Kind::Switch) {
            for k in d.ifaces.keys() {
                if let Ok(f) = sim.l2_flood(&d.id, k) {
                    let mac = mac_of(&d.id, k);
                    now.extend(f.visits.into_iter().map(|v| (v, mac.clone())));
                }
            }
        }
        for (id, t) in &mut self.mac {
            t.retain(|e| now.contains(&(Visit { sw: id.clone(), vlan: e.vlan, port: e.port.clone() }, e.mac.clone())));
        }
        self.mac.retain(|_, t| !t.is_empty());
    }
}

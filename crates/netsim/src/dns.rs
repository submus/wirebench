//! DNS: a host asks its DNS server for a name. The query is a real round trip
//! through the network, so a broken route to the server breaks name lookups too.

use crate::ip::parse_ip;
use crate::{Device, Sim};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lookup {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    /// The DNS server's address and name, when one was asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_name: Option<String>,
    /// Devices the query crossed, for animation.
    pub path: Vec<String>,
    /// Why it failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

pub fn normalize(name: &str) -> String {
    name.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// The address `d` has a record for.
pub fn answer(d: &Device, name: &str) -> Option<String> {
    let n = normalize(name);
    d.records.iter().find(|r| normalize(&r.name) == n).map(|r| r.ip.trim().to_string())
}

/// Resolve `name` from device `src`. An IP address resolves to itself.
pub fn resolve(sim: &Sim, src: &str, name: &str) -> Lookup {
    let fail = |reason: String, server: Option<(&str, &str)>, path: Vec<String>| Lookup {
        ok: false,
        ip: None,
        server: server.map(|s| s.0.to_string()),
        server_name: server.map(|s| s.1.to_string()),
        path,
        reason: Some(reason),
    };
    let name = name.trim();
    if parse_ip(name).is_some() {
        return Lookup { ok: true, ip: Some(name.to_string()), server: None, server_name: None, path: vec![], reason: None };
    }
    let Some(d) = sim.dev(src) else { return fail("Unknown device".into(), None, vec![]) };
    // A DNS server answers its own questions.
    if let Some(ip) = answer(d, name) {
        return Lookup { ok: true, ip: Some(ip), server: None, server_name: Some(d.name.clone()), path: vec![], reason: None };
    }
    let server = d.dns.trim();
    if parse_ip(server).is_none() {
        let why = if d.dhcp { "got no DNS server from DHCP" } else { "has no DNS server set" };
        return fail(format!("Cannot look up {name}: {} {why}", d.name), None, vec![]);
    }
    let p = sim.ping(src, server);
    if !p.ok {
        let path = p.request.path.clone();
        return fail(format!("DNS server {server} did not answer: {}", p.message), Some((server, "")), path);
    }
    let sd = sim.dev(p.request.path.last().unwrap()).unwrap();
    let path = p.request.path.clone();
    if sd.records.is_empty() {
        return fail(format!("{server} ({}) is not a DNS server", sd.name), Some((server, &sd.name)), path);
    }
    match answer(sd, name) {
        Some(ip) => Lookup { ok: true, ip: Some(ip), server: Some(server.into()), server_name: Some(sd.name.clone()), path, reason: None },
        None => fail(format!("{} has no record for {name}", sd.name), Some((server, &sd.name)), path),
    }
}

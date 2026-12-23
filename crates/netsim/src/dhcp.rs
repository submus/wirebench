//! DHCP: a host broadcasts for an address; a router or server on the same
//! VLAN answers from a pool, or a router relays the request (`helper`) to a
//! server elsewhere. The engine only picks the lease; the UI stores it on the client.

use crate::ip::{mask, parse_ip, same_net, to_ip};
use crate::{Device, Kind, Pool, Sim};
use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lease {
    pub ip: String,
    pub prefix: u8,
    pub gateway: String,
    pub dns: String,
    /// Name of the device that handed it out.
    pub server: String,
    pub pool: String,
    /// The relaying router, when the server is on another network.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DhcpResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lease: Option<Lease>,
    /// Devices the request crossed to reach the server, for animation.
    pub path: Vec<String>,
    pub message: String,
}

impl DhcpResult {
    fn fail(message: String, path: Vec<String>) -> Self {
        Self { ok: false, lease: None, path, message }
    }
}

/// Which of `d`'s pools serves clients on the network of `addr`.
fn pool_for<'p>(d: &'p Device, addr: &str) -> Option<&'p Pool> {
    d.pools.iter().filter(|p| same_net(&p.net, addr, p.prefix)).max_by_key(|p| p.prefix)
}

/// Pick an address from `pool` for `client`: keep its current one if it is free and in range,
/// otherwise the first address nobody in the network uses.
fn allocate(sim: &Sim, pool: &Pool, client: &Device) -> Option<String> {
    let base = parse_ip(&pool.net)? & mask(pool.prefix);
    let bcast = base | !mask(pool.prefix);
    let (lo, hi) = if pool.prefix >= 31 { (base, bcast) } else { (base + 1, bcast - 1) };
    let first = parse_ip(&pool.start).filter(|a| (lo..=hi).contains(a)).unwrap_or(lo);
    let last = parse_ip(&pool.end).filter(|a| (first..=hi).contains(a)).unwrap_or(hi);
    let mut used: HashSet<u32> = sim
        .net()
        .devices
        .iter()
        .filter(|d| d.id != client.id)
        .flat_map(|d| d.ifaces.values().filter_map(|f| parse_ip(&f.ip)))
        .collect();
    used.extend(parse_ip(&pool.gateway));
    used.extend(parse_ip(&pool.dns));
    if let Some(cur) = parse_ip(&client.host_iface().ip) {
        if (first..=last).contains(&cur) && !used.contains(&cur) {
            return Some(to_ip(cur));
        }
    }
    (first..=last).find(|a| !used.contains(a)).map(to_ip)
}

fn lease(sim: &Sim, server: &Device, pool: &Pool, client: &Device, relay: Option<&Device>) -> Result<Lease, String> {
    let ip = allocate(sim, pool, client).ok_or_else(|| format!("{}: pool {} has no free addresses", server.name, pool_name(pool)))?;
    Ok(Lease {
        ip,
        prefix: pool.prefix,
        gateway: pool.gateway.trim().to_string(),
        dns: pool.dns.trim().to_string(),
        server: server.name.clone(),
        pool: pool_name(pool),
        relay: relay.map(|r| r.name.clone()),
    })
}

pub fn pool_name(p: &Pool) -> String {
    if p.name.trim().is_empty() {
        format!("{}/{}", p.net.trim(), p.prefix)
    } else {
        p.name.trim().to_string()
    }
}

/// A host asks for an address.
pub fn request(sim: &Sim, client_id: &str) -> DhcpResult {
    let Some(client) = sim.dev(client_id) else {
        return DhcpResult::fail("Unknown device".into(), vec![]);
    };
    if !client.kind.is_host() {
        return DhcpResult::fail(format!("{} cannot be a DHCP client", client.name), vec![]);
    }
    let hits = match sim.l2_flood(&client.id, "eth0") {
        Ok(f) => f.hits,
        Err(crate::L2Miss::Unplugged) => return DhcpResult::fail(format!("{} is not cabled", client.name), vec![client.id.clone()]),
        Err(_) => return DhcpResult::fail(format!("{} eth0 is shut down", client.name), vec![client.id.clone()]),
    };
    let mut problems: Vec<String> = vec![];
    for hit in &hits {
        let d = hit.dev;
        let f = &d.ifaces[&hit.iface];
        let path = [vec![client.id.clone()], hit.path.clone()].concat();
        if parse_ip(&f.ip).is_none() {
            continue;
        }
        // A DHCP server right here on the segment.
        if let Some(pool) = pool_for(d, &f.ip) {
            match lease(sim, d, pool, client, None) {
                Ok(l) => return ok(l, path),
                Err(e) => problems.push(e),
            }
            continue;
        }
        let relays = d.kind == Kind::Router && parse_ip(&f.helper).is_some();
        if !d.pools.is_empty() && !relays {
            let hint = if d.kind == Kind::Router { " and no helper address to relay to" } else { "" };
            problems.push(format!("{} has no pool for {}{hint}", d.name, crate::ip::net_of(&f.ip, f.prefix)));
            continue;
        }
        // A router relaying to a server elsewhere.
        if d.kind == Kind::Router && parse_ip(&f.helper).is_some() {
            let helper = f.helper.trim();
            let there = sim.route(&d.id, helper);
            if !there.ok {
                problems.push(format!("{} could not relay to {helper}: {}", d.name, there.reason.unwrap_or_default()));
                continue;
            }
            let full = [path, there.path[1..].to_vec()].concat();
            let server = sim.dev(there.path.last().unwrap()).unwrap();
            if server.pools.is_empty() {
                problems.push(format!("{helper} ({}) is not a DHCP server", server.name));
                continue;
            }
            let Some(pool) = pool_for(server, &f.ip) else {
                problems.push(format!("{} has no pool for {}", server.name, crate::ip::net_of(&f.ip, f.prefix)));
                continue;
            };
            let back = sim.route(&server.id, f.ip.trim());
            if !back.ok {
                problems.push(format!("{}'s answer cannot get back to {}: {}", server.name, d.name, back.reason.unwrap_or_default()));
                continue;
            }
            match lease(sim, server, pool, client, Some(d)) {
                Ok(l) => return ok(l, full),
                Err(e) => problems.push(e),
            }
        }
    }
    let message = match problems.first() {
        Some(p) => format!("No DHCP offer: {p}"),
        None => "No DHCP server answered on this network (check VLANs, or add a helper address on the router)".into(),
    };
    DhcpResult::fail(message, vec![client.id.clone()])
}

fn ok(lease: Lease, path: Vec<String>) -> DhcpResult {
    let via = lease.relay.as_ref().map(|r| format!(" via {r}")).unwrap_or_default();
    let message = format!("Leased {}/{} from {}{via}", lease.ip, lease.prefix, lease.server);
    DhcpResult { ok: true, lease: Some(lease), path, message }
}

/// Hosts that currently hold an address from one of `server`'s pools, as (pool name, client name, ip).
pub fn bindings(sim: &Sim, server: &Device) -> Vec<(String, String, String)> {
    let mut v = vec![];
    for d in sim.net().devices.iter().filter(|d| d.dhcp && d.kind.is_host()) {
        let f = d.host_iface();
        if parse_ip(&f.ip).is_none() {
            continue;
        }
        if let Some(p) = pool_for(server, &f.ip) {
            v.push((pool_name(p), d.name.clone(), f.ip.trim().to_string()));
        }
    }
    v.sort();
    v
}

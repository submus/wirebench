//! The per-device terminal. Each command is answered from the current network,
//! so what it prints always matches the canvas. Words can be shortened
//! (`sh ip ro` for `show ip route`) as long as each is a prefix.

use crate::dhcp::{self, Lease};
use crate::dns;
use crate::config;
use crate::ip::{mask_str, net_of, parse_ip};
use crate::tables::{mac_of, owner, Tables};
use crate::{port_label, ports, split_key, Device, Kind, PortMode, Sim};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Line {
    pub text: String,
    /// `out` (plain), `ok`, `bad`, `hint` (teaching note), `head` (table header).
    pub cls: &'static str,
}

/// What a terminal remembers between commands. The UI keeps it and passes it in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    /// Where the prompt is: empty, or a configuration mode (see [`crate::config`]).
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub tables: Tables,
}

/// A path for the UI to animate, and what kind of traffic it is.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Anim {
    pub path: Vec<String>,
    /// `request`, `reply`, `fail`, `dhcp` or `dns`.
    pub kind: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    pub lines: Vec<Line>,
    pub anims: Vec<Anim>,
    /// A new DHCP lease the UI should store on the device.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lease: Option<Lease>,
    /// The device gave up its DHCP address.
    pub release: bool,
    /// Clear the screen.
    pub clear: bool,
    /// The prompt moved to another mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// The device with its new configuration, when the command changed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<Device>,
    /// The ARP and MAC tables, when the command's traffic changed them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tables: Option<Tables>,
    /// For `ping`: every hop of the request and reply, played with the step-through animation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub walkthrough: Option<crate::hops::Walkthrough>,
}

impl Output {
    pub(crate) fn say(&mut self, cls: &'static str, text: impl Into<String>) {
        self.lines.push(Line { text: text.into(), cls });
    }
    pub(crate) fn out(&mut self, text: impl Into<String>) {
        self.say("out", text);
    }
    fn table(&mut self, head: &[&str], rows: Vec<Vec<String>>) {
        let mut w: Vec<usize> = head.iter().map(|h| h.len()).collect();
        for r in &rows {
            for (i, c) in r.iter().enumerate() {
                w[i] = w[i].max(c.chars().count());
            }
        }
        let fmt = |cells: Vec<String>| cells.iter().enumerate().map(|(i, c)| format!("{c:<width$}", width = w[i] + 2)).collect::<String>().trim_end().to_string();
        self.say("head", fmt(head.iter().map(|s| s.to_string()).collect()));
        for r in rows {
            self.out(fmt(r));
        }
    }
}

/// Does `tokens` start with an abbreviation of `pattern`? Returns the remaining words.
pub(crate) fn cmd<'t>(tokens: &'t [&'t str], pattern: &str) -> Option<&'t [&'t str]> {
    let words: Vec<&str> = pattern.split(' ').collect();
    if tokens.len() < words.len() {
        return None;
    }
    let hit = words.iter().zip(tokens).all(|(w, t)| !t.is_empty() && w.starts_with(&t.to_ascii_lowercase()));
    hit.then(|| &tokens[words.len()..])
}

const HOST_HELP: &[(&str, &str)] = &[
    ("ipconfig", "show this computer's address settings"),
    ("ipconfig /renew", "ask DHCP for an address"),
    ("ipconfig /release", "give the DHCP address back"),
    ("ipconfig <ip> <mask> [gateway]", "set a static address"),
    ("ipconfig /dns <ip>", "set the DNS server"),
    ("arp -a", "neighbours this computer has learned"),
    ("arp -d", "forget them"),
    ("ping <ip|name>", "send four echo requests"),
    ("tracert <ip|name>", "list the routers on the way"),
    ("nslookup <name>", "ask the DNS server for a name"),
    ("clear", "clear the screen"),
];
const ROUTER_HELP: &[(&str, &str)] = &[
    ("ping <ip>", "send four echo requests"),
    ("traceroute <ip>", "list the routers on the way"),
    ("show ip route", "the routing table"),
    ("show ip interface brief", "interfaces, addresses and status"),
    ("show arp", "neighbours this router has learned"),
    ("show dhcp", "DHCP pools and the hosts using them"),
    ("show running-config", "this router's whole configuration"),
    ("configure terminal", "change the configuration by typing"),
    ("clear arp", "forget the learned neighbours"),
    ("clear", "clear the screen"),
];
const SWITCH_HELP: &[(&str, &str)] = &[
    ("show mac address-table", "which address was heard on which port"),
    ("show vlan", "VLANs and their access ports"),
    ("show interfaces trunk", "trunk ports and the VLANs they carry"),
    ("show interfaces status", "every port, its mode and what it connects to"),
    ("show running-config", "this switch's whole configuration"),
    ("configure terminal", "change the configuration by typing"),
    ("clear mac address-table", "forget the learned addresses"),
    ("clear", "clear the screen"),
];

pub fn run(net: &crate::Network, dev_id: &str, line: &str, session: &Session) -> Output {
    let sim = Sim::new(net);
    let mut o = Output::default();
    let Some(d) = sim.dev(dev_id) else {
        o.say("bad", "Unknown device");
        return o;
    };
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let mut t = tokens.as_slice();
    if t.is_empty() {
        return o;
    }
    // Entries that stopped being true since the last command are gone before anyone looks.
    let mut tables = session.tables.clone();
    tables.prune(&sim);
    // The interface or pool being configured may have been removed on the canvas meanwhile.
    let mode = config::current_mode(d, &session.mode);
    if mode != session.mode {
        o.mode = Some(mode.clone());
    }
    // `do show ...` is how real gear runs a show command while configuring. Here `do` is optional.
    if !mode.is_empty() && t.len() > 1 && t[0].eq_ignore_ascii_case("do") {
        t = &t[1..];
    }
    let forget = cmd(t, "clear arp").is_some() || cmd(t, "clear ip arp").is_some() || cmd(t, "clear mac").is_some();
    if forget && t.len() > 1 {
        tables.arp.remove(&d.id);
        tables.mac.remove(&d.id);
        o.tables = Some(tables);
        o.say("ok", "Learned entries cleared.");
        return o;
    }
    if cmd(t, "clear").is_some() || cmd(t, "cls").is_some() {
        o.clear = true;
        return o;
    }
    if t[0] == "?" || cmd(t, "help").is_some() {
        if !mode.is_empty() {
            config::help(d, &mode, &mut o);
            return o;
        }
        let help = match d.kind {
            Kind::Pc | Kind::Server => HOST_HELP,
            Kind::Router => ROUTER_HELP,
            Kind::Switch => SWITCH_HELP,
        };
        o.say("head", format!("Commands on {}:", d.name));
        let w = help.iter().map(|h| h.0.len()).max().unwrap_or(0);
        for (c, what) in help {
            o.out(format!("  {c:<w$}   {what}"));
        }
        o.say("hint", "Words can be shortened, e.g. \"sh ip ro\".");
        return o;
    }
    if config::run(&sim, d, &mode, t, &mut o) {
        return o;
    }
    if t.len() == 1 && cmd(t, "hostname").is_some() {
        o.out(d.name.clone());
        return o;
    }

    match d.kind {
        Kind::Pc | Kind::Server => {
            if let Some(rest) = cmd(t, "ipconfig") {
                match rest.first().map(|s| s.to_ascii_lowercase()) {
                    Some(a) if a == "/renew" => renew(&sim, d, &mut tables, &mut o),
                    Some(a) if a == "/release" => release(d, &mut o),
                    Some(a) if !a.starts_with('/') => config::set_host_address(&sim, d, rest, &mut o),
                    Some(a) if a == "/dns" => config::set_host_dns(d, &rest[1..], &mut o),
                    _ => ipconfig(d, &mut o),
                }
                return o;
            }
            if let Some(rest) = cmd(t, "arp") {
                if rest.first().is_some_and(|a| a.eq_ignore_ascii_case("-d")) {
                    tables.arp.remove(&d.id);
                    o.tables = Some(tables);
                    o.say("ok", "Learned entries cleared.");
                } else {
                    show_arp(&sim, d, &tables, &mut o);
                }
                return o;
            }
            if let Some(rest) = cmd(t, "ping") {
                ping(&sim, d, rest, &mut tables, &mut o);
                return o;
            }
            if let Some(rest) = cmd(t, "tracert").or_else(|| cmd(t, "traceroute")) {
                traceroute(&sim, d, rest, &mut tables, &mut o);
                return o;
            }
            if let Some(rest) = cmd(t, "nslookup") {
                nslookup(&sim, d, rest, &mut tables, &mut o);
                return o;
            }
        }
        Kind::Router => {
            if let Some(rest) = cmd(t, "ping") {
                ping(&sim, d, rest, &mut tables, &mut o);
                return o;
            }
            if let Some(rest) = cmd(t, "traceroute").or_else(|| cmd(t, "tracert")) {
                traceroute(&sim, d, rest, &mut tables, &mut o);
                return o;
            }
            if cmd(t, "show ip route").is_some() {
                show_route(&sim, d, &mut o);
                return o;
            }
            if cmd(t, "show ip interface").is_some() || cmd(t, "show interfaces").is_some() {
                show_router_ifaces(&sim, d, &mut o);
                return o;
            }
            if cmd(t, "show arp").is_some() || cmd(t, "show ip arp").is_some() {
                show_arp(&sim, d, &tables, &mut o);
                return o;
            }
            if cmd(t, "show dhcp").is_some() || cmd(t, "show ip dhcp").is_some() {
                show_dhcp(&sim, d, &mut o);
                return o;
            }
            if cmd(t, "show running-config").is_some() || cmd(t, "show config").is_some() {
                show_config(d, &mut o);
                return o;
            }
        }
        Kind::Switch => {
            if cmd(t, "show mac").is_some() {
                show_mac(&sim, d, &tables, &mut o);
                return o;
            }
            if cmd(t, "show running-config").is_some() || cmd(t, "show config").is_some() {
                show_switch_config(d, &mut o);
                return o;
            }
            if cmd(t, "show vlan").is_some() {
                show_vlan(d, &mut o);
                return o;
            }
            if cmd(t, "show interfaces trunk").is_some() {
                show_trunks(&sim, d, &mut o);
                return o;
            }
            if cmd(t, "show interfaces").is_some() {
                show_switch_ports(&sim, d, &mut o);
                return o;
            }
            if cmd(t, "ping").is_some() || cmd(t, "traceroute").is_some() {
                o.say("bad", "This switch has no IP address, so it cannot ping. Try from a PC or a router.");
                return o;
            }
        }
    }
    o.say("bad", format!("Unknown command: {}", line.trim()));
    if mode.is_empty() && config::is_config_word(d, t[0]) {
        o.say("hint", "That changes the configuration. Type configure terminal first.");
    } else {
        o.say("hint", "Type help to see what this device understands here.");
    }
    o
}

fn or_dash(s: &str) -> String {
    if s.trim().is_empty() { "-".into() } else { s.trim().to_string() }
}

fn ipconfig(d: &Device, o: &mut Output) {
    let f = d.host_iface();
    o.say("head", "Ethernet adapter eth0:");
    let has = parse_ip(&f.ip).is_some();
    o.out(format!("   Address source . . : {}", if d.dhcp { "DHCP" } else { "static" }));
    o.out(format!("   Hardware address . : {}", mac_of(&d.id, "eth0")));
    o.out(format!("   IPv4 address . . . : {}", if has { f.ip.trim().to_string() } else { "-".into() }));
    o.out(format!("   Subnet mask  . . . : {}", if has { mask_str(f.prefix) } else { "-".into() }));
    o.out(format!("   Default gateway  . : {}", or_dash(&d.gw)));
    o.out(format!("   DNS server . . . . : {}", or_dash(&d.dns)));
    if d.dhcp && !has {
        o.say("hint", "No address yet. Run ipconfig /renew to ask DHCP.");
    }
}

fn renew(sim: &Sim, d: &Device, tables: &mut Tables, o: &mut Output) {
    let r = dhcp::request(sim, &d.id);
    learn_dhcp(sim, d, r.lease.as_ref(), tables);
    o.tables = Some(tables.clone());
    if r.path.len() > 1 {
        o.anims.push(Anim { path: r.path.clone(), kind: if r.ok { "dhcp" } else { "fail" } });
    }
    match r.lease {
        Some(l) => {
            o.say("ok", format!("DHCP: {}", r.message));
            o.out(format!("   IPv4 address . . . : {}", l.ip));
            o.out(format!("   Subnet mask  . . . : {}", mask_str(l.prefix)));
            o.out(format!("   Default gateway  . : {}", or_dash(&l.gateway)));
            o.out(format!("   DNS server . . . . : {}", or_dash(&l.dns)));
            o.lease = Some(l);
        }
        None => {
            o.say("bad", "DHCP request timed out.");
            o.say("hint", format!("Why: {}", r.message));
        }
    }
}

/// What the network learns from a DHCP exchange: the client's broadcast, and the relay's trip to the server.
fn learn_dhcp(sim: &Sim, d: &Device, lease: Option<&Lease>, tables: &mut Tables) {
    let answered_by = lease.map(|l| l.relay.as_ref().unwrap_or(&l.server));
    let hits = sim.l2_flood(&d.id, "eth0").map(|f| f.hits).unwrap_or_default();
    let hit = hits.iter().find(|h| Some(&h.dev.name) == answered_by);
    tables.observe_broadcast(sim, &d.id, hit);
    let (Some(h), true) = (hit, lease.is_some_and(|l| l.relay.is_some())) else { return };
    let f = &h.dev.ifaces[&h.iface];
    let there = sim.route(&h.dev.id, f.helper.trim());
    tables.observe(sim, &there);
    if let Some(server) = there.path.last().filter(|_| there.ok) {
        tables.observe(sim, &sim.route(server, f.ip.trim()));
    }
}

/// Resolve a name, and let the network learn from the question and answer.
fn lookup(sim: &Sim, d: &Device, name: &str, tables: &mut Tables, o: &mut Output) -> dns::Lookup {
    let r = dns::resolve(sim, &d.id, name);
    if r.server.is_some() {
        tables.observe_ping(sim, &sim.ping(&d.id, &d.dns));
        o.tables = Some(tables.clone());
    }
    r
}

fn show_arp(sim: &Sim, d: &Device, tables: &Tables, o: &mut Output) {
    let Some(t) = tables.arp.get(&d.id) else {
        o.out("The ARP table is empty.");
        o.say("hint", "It fills up as this device talks to its neighbours. Ping something, then look again.");
        return;
    };
    let mut t = t.clone();
    t.sort_by_key(|e| parse_ip(&e.ip));
    let name = |mac: &str| owner(sim, mac).map(|x| x.name.clone()).unwrap_or_default();
    let rows = t.iter().map(|e| vec![e.ip.clone(), e.mac.clone(), port_label(d.kind, &e.iface), name(&e.mac)]).collect();
    o.table(&["Address", "Hardware address", "Interface", "Belongs to"], rows);
}

fn show_mac(sim: &Sim, d: &Device, tables: &Tables, o: &mut Output) {
    let Some(t) = tables.mac.get(&d.id) else {
        o.out("The MAC address table is empty.");
        o.say("hint", "A switch learns an address when a frame from it comes in. Send a ping through this switch, then look again.");
        return;
    };
    let mut t = t.clone();
    t.sort_by(|a, b| (a.vlan, &a.port, &a.mac).cmp(&(b.vlan, &b.port, &b.mac)));
    let name = |mac: &str| owner(sim, mac).map(|x| x.name.clone()).unwrap_or_default();
    let rows = t.iter().map(|e| vec![e.vlan.to_string(), e.mac.clone(), port_label(d.kind, &e.port), name(&e.mac)]).collect();
    o.table(&["VLAN", "Hardware address", "Port", "Belongs to"], rows);
}

/// Printed in the words configure mode takes, so it can be pasted back.
fn show_switch_config(d: &Device, o: &mut Output) {
    o.out(format!("hostname {}", d.name));
    for (p, f) in switch_ports(d) {
        o.out(format!("interface {}", port_label(d.kind, &p)));
        match f.mode {
            PortMode::Access => {
                o.out("  switchport mode access");
                o.out(format!("  switchport access vlan {}", f.vlan));
            }
            PortMode::Trunk => {
                o.out("  switchport mode trunk");
                o.out(format!("  switchport trunk allowed vlan {}", vlan_list(&f.allowed)));
                o.out(format!("  switchport trunk native vlan {}", f.native));
            }
        }
        if f.shutdown {
            o.out("  shutdown");
        }
    }
}

fn release(d: &Device, o: &mut Output) {
    if !d.dhcp {
        o.say("bad", "This adapter has a static address; there is nothing to release.");
        return;
    }
    o.release = true;
    o.say("ok", "Address released.");
}

/// Resolve the target of ping/traceroute, printing DNS trouble.
fn target(sim: &Sim, d: &Device, rest: &[&str], tables: &mut Tables, o: &mut Output) -> Option<(String, String)> {
    let Some(name) = rest.iter().find(|w| !w.starts_with('-')) else {
        o.say("bad", "Give an address or a name, e.g. ping 192.168.1.10");
        return None;
    };
    if parse_ip(name).is_some() {
        return Some((name.to_string(), name.to_string()));
    }
    if name.split('.').all(|p| p.chars().all(|c| c.is_ascii_digit())) {
        o.say("bad", format!("{name} is not a valid IP address"));
        return None;
    }
    let r = lookup(sim, d, name, tables, o);
    if r.path.len() > 1 {
        o.anims.push(Anim { path: r.path.clone(), kind: if r.ok { "dns" } else { "fail" } });
    }
    match r.ip {
        Some(ip) => Some((ip.clone(), format!("{name} [{ip}]"))),
        None => {
            o.say("bad", format!("Could not find host {name}."));
            o.say("hint", format!("Why: {}", r.reason.unwrap_or_default()));
            None
        }
    }
}

fn ping(sim: &Sim, d: &Device, rest: &[&str], tables: &mut Tables, o: &mut Output) {
    let Some((ip, shown)) = target(sim, d, rest, tables, o) else { return };
    let w = sim.walkthrough(&d.id, &ip);
    let r = w.result.clone();
    tables.observe_ping(sim, &r);
    o.tables = Some(tables.clone());
    o.walkthrough = Some(w);
    o.out(format!("Pinging {shown} with 32 bytes of data:"));
    let received = if r.ok {
        let target = sim.dev(r.request.path.last().unwrap()).unwrap();
        let base = if target.kind == Kind::Router { 255 } else { 128 };
        let routers = r.reply.as_ref().map(|t| t.hops.len().saturating_sub(1)).unwrap_or(0);
        for _ in 0..4 {
            o.say("ok", format!("Reply from {ip}: bytes=32 time<1ms TTL={}", base - routers));
        }
        4
    } else {
        for _ in 0..4 {
            o.say("bad", "Request timed out.");
        }
        0
    };
    o.out(format!("Ping statistics for {ip}: sent 4, received {received}, lost {} ({}% loss)", 4 - received, (4 - received) * 25));
    if !r.ok {
        let why = r.reply.as_ref().filter(|t| !t.ok).map(|t| format!("the reply could not get back: {}", t.reason.clone().unwrap_or_default()));
        o.say("hint", format!("Why: {}", why.unwrap_or_else(|| r.message.clone())));
    }
}

fn traceroute(sim: &Sim, d: &Device, rest: &[&str], tables: &mut Tables, o: &mut Output) {
    let Some((ip, shown)) = target(sim, d, rest, tables, o) else { return };
    let t = sim.route(&d.id, &ip);
    tables.observe(sim, &t);
    o.out(format!("Tracing route to {shown}, at most 30 hops:"));
    o.anims.push(Anim { path: t.path.clone(), kind: if t.ok { "request" } else { "fail" } });
    let src_ip = sim.source_ip(d, &ip);
    let mut n = 0;
    for h in &t.hops {
        n += 1;
        let hd = sim.dev(&h.dev).unwrap();
        // The hop's answer has to find its own way back.
        let back = sim.route(&hd.id, &src_ip);
        tables.observe(sim, &back);
        if back.ok {
            o.out(format!("{n:>3}   <1 ms   {:<15}  {}", h.ip, hd.name));
        } else {
            o.say("bad", format!("{n:>3}    *      Request timed out."));
            o.say("hint", format!("      {} answered, but the answer could not get back: {}", hd.name, back.reason.unwrap_or_default()));
        }
    }
    o.tables = Some(tables.clone());
    if t.ok {
        o.say("ok", "Trace complete.");
    } else {
        o.say("bad", format!("{:>3}    *      Request timed out.", n + 1));
        o.say("hint", format!("Why it stopped: {}", t.reason.unwrap_or_default()));
    }
}

fn nslookup(sim: &Sim, d: &Device, rest: &[&str], tables: &mut Tables, o: &mut Output) {
    let Some(name) = rest.first() else {
        o.say("bad", "Give a name, e.g. nslookup web.lab");
        return;
    };
    let r = lookup(sim, d, name, tables, o);
    if r.path.len() > 1 {
        o.anims.push(Anim { path: r.path.clone(), kind: if r.ok { "dns" } else { "fail" } });
    }
    if let Some(s) = &r.server {
        o.out(format!("Server:   {s}{}", r.server_name.as_ref().filter(|n| !n.is_empty()).map(|n| format!(" ({n})")).unwrap_or_default()));
    }
    match r.ip {
        Some(ip) => {
            o.out(format!("Name:     {}", dns::normalize(name)));
            o.say("ok", format!("Address:  {ip}"));
        }
        None => {
            o.say("bad", format!("*** Can't find {name}"));
            o.say("hint", format!("Why: {}", r.reason.unwrap_or_default()));
        }
    }
}

fn show_route(sim: &Sim, d: &Device, o: &mut Output) {
    o.say("head", "Codes: C connected, S static, * default");
    let mut any = false;
    for (k, f) in Sim::router_ifaces(d) {
        if sim.iface_up(d, &k) {
            any = true;
            o.out(format!("C    {:<18} directly connected, {}", net_of(&f.ip, f.prefix), port_label(d.kind, &k)));
        }
    }
    let mut routes = d.routes.clone();
    routes.sort_by_key(|r| std::cmp::Reverse(r.prefix));
    for r in routes {
        any = true;
        let code = if r.prefix == 0 { "S*" } else { "S " };
        o.out(format!("{code}   {:<18} via {}", net_of(&r.net, r.prefix), r.via.trim()));
    }
    if !any {
        o.say("hint", "The table is empty: give an interface an address and cable it.");
    }
}

fn status(sim: &Sim, d: &Device, key: &str) -> String {
    let (port, _) = split_key(key);
    let f = &d.ifaces[key];
    if f.shutdown || d.ifaces.get(port).is_some_and(|p| p.shutdown) {
        "admin down".into()
    } else if sim.iface_up(d, key) {
        "up".into()
    } else {
        "down".into()
    }
}

fn sorted_keys(d: &Device) -> Vec<String> {
    let mut keys: Vec<String> = d.ifaces.keys().cloned().collect();
    keys.sort_by_key(|k| {
        let (p, s) = split_key(k);
        (p.to_string(), s.map(|v| v.parse::<u32>().unwrap_or(0)))
    });
    keys
}

fn show_router_ifaces(sim: &Sim, d: &Device, o: &mut Output) {
    let rows = sorted_keys(d)
        .into_iter()
        .map(|k| {
            let f = &d.ifaces[&k];
            let ip = if parse_ip(&f.ip).is_some() { format!("{}/{}", f.ip.trim(), f.prefix) } else { "unassigned".into() };
            let (port, sub) = split_key(&k);
            let extra = match sub {
                Some(_) => format!("vlan {}", f.vlan),
                None => sim.peer(&d.id, port).map(|p| format!("to {}", p.name)).unwrap_or_default(),
            };
            let helper = if parse_ip(&f.helper).is_some() { format!(" helper {}", f.helper.trim()) } else { String::new() };
            vec![port_label(d.kind, &k), ip, status(sim, d, &k), format!("{extra}{helper}")]
        })
        .collect();
    o.table(&["Interface", "Address", "Status", "Notes"], rows);
}

fn show_dhcp(sim: &Sim, d: &Device, o: &mut Output) {
    if d.pools.is_empty() {
        o.out("No DHCP pools on this device.");
        let relays: Vec<String> = sorted_keys(d)
            .into_iter()
            .filter(|k| parse_ip(&d.ifaces[k].helper).is_some())
            .map(|k| format!("{} relays to {}", port_label(d.kind, &k), d.ifaces[&k].helper.trim()))
            .collect();
        for r in relays {
            o.out(r);
        }
        return;
    }
    let rows = d
        .pools
        .iter()
        .map(|p| {
            let range = match (p.start.trim(), p.end.trim()) {
                ("", "") => "whole subnet".to_string(),
                (a, b) => format!("{} - {}", or_dash(a), or_dash(b)),
            };
            vec![dhcp::pool_name(p), net_of(&p.net, p.prefix), range, or_dash(&p.gateway), or_dash(&p.dns)]
        })
        .collect();
    o.table(&["Pool", "Network", "Range", "Gateway", "DNS"], rows);
    let b = dhcp::bindings(sim, d);
    o.out("");
    if b.is_empty() {
        o.out("No hosts hold a lease from these pools yet.");
    } else {
        o.table(&["Pool", "Host", "Address"], b.into_iter().map(|(p, h, ip)| vec![p, h, ip]).collect());
    }
}

fn show_config(d: &Device, o: &mut Output) {
    o.out(format!("hostname {}", d.name));
    for k in sorted_keys(d) {
        let f = &d.ifaces[&k];
        o.out(format!("interface {}", port_label(d.kind, &k)));
        if k.contains('.') {
            o.out(format!("  vlan {}", f.vlan));
        }
        if parse_ip(&f.ip).is_some() {
            o.out(format!("  ip address {} {}", f.ip.trim(), mask_str(f.prefix)));
        } else {
            o.out("  no ip address");
        }
        if parse_ip(&f.helper).is_some() {
            o.out(format!("  dhcp helper {}", f.helper.trim()));
        }
        if f.shutdown {
            o.out("  shutdown");
        }
    }
    for r in &d.routes {
        o.out(format!("route {} {} via {}", r.net.trim(), mask_str(r.prefix), r.via.trim()));
    }
    for p in &d.pools {
        o.out(format!("dhcp pool {}", dhcp::pool_name(p)));
        if !p.net.trim().is_empty() {
            o.out(format!("  network {} {}", p.net.trim(), mask_str(p.prefix)));
        }
        if !p.start.trim().is_empty() || !p.end.trim().is_empty() {
            o.out(format!("  range {} {}", or_dash(&p.start), or_dash(&p.end)));
        }
        if !p.gateway.trim().is_empty() {
            o.out(format!("  gateway {}", p.gateway.trim()));
        }
        if !p.dns.trim().is_empty() {
            o.out(format!("  dns {}", p.dns.trim()));
        }
    }
}

fn switch_ports(d: &Device) -> Vec<(String, crate::Iface)> {
    ports(Kind::Switch).into_iter().map(|p| (p.clone(), d.ifaces.get(&p).cloned().unwrap_or_default())).collect()
}

fn vlan_list(v: &[u16]) -> String {
    if v.is_empty() {
        return "all".into();
    }
    let mut v = v.to_vec();
    v.sort();
    v.dedup();
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

fn show_vlan(d: &Device, o: &mut Output) {
    let mut by: BTreeMap<u16, Vec<String>> = BTreeMap::from([(1, vec![])]);
    for (p, f) in switch_ports(d) {
        if f.mode == PortMode::Access {
            by.entry(f.vlan).or_default().push(p.trim_start_matches('p').to_string());
        }
    }
    let rows = by.into_iter().map(|(v, ps)| vec![v.to_string(), if ps.is_empty() { "-".into() } else { ps.join(", ") }]).collect();
    o.table(&["VLAN", "Access ports"], rows);
    let trunks: Vec<String> = switch_ports(d).into_iter().filter(|(_, f)| f.mode == PortMode::Trunk).map(|(p, _)| p.trim_start_matches('p').to_string()).collect();
    if !trunks.is_empty() {
        o.say("hint", format!("Trunk ports (carry several VLANs): {}", trunks.join(", ")));
    }
}

fn show_trunks(sim: &Sim, d: &Device, o: &mut Output) {
    let rows: Vec<Vec<String>> = switch_ports(d)
        .into_iter()
        .filter(|(_, f)| f.mode == PortMode::Trunk)
        .map(|(p, f)| {
            let peer = sim.peer(&d.id, &p).map(|x| x.name.clone()).unwrap_or_else(|| "-".into());
            vec![port_label(d.kind, &p), f.native.to_string(), vlan_list(&f.allowed), peer]
        })
        .collect();
    if rows.is_empty() {
        o.out("No trunk ports. Every port is an access port.");
        return;
    }
    o.table(&["Port", "Native", "Allowed VLANs", "Connected to"], rows);
}

fn show_switch_ports(sim: &Sim, d: &Device, o: &mut Output) {
    let rows = switch_ports(d)
        .into_iter()
        .map(|(p, f)| {
            let peer = sim.peer(&d.id, &p);
            let st = if f.shutdown { "admin down" } else if peer.is_some() { "connected" } else { "notconnect" };
            let vlan = match f.mode {
                PortMode::Access => f.vlan.to_string(),
                PortMode::Trunk => format!("trunk ({})", vlan_list(&f.allowed)),
            };
            vec![port_label(d.kind, &p), st.to_string(), vlan, peer.map(|x| x.name.clone()).unwrap_or_else(|| "-".into())]
        })
        .collect();
    o.table(&["Port", "Status", "VLAN", "Connected to"], rows);
}

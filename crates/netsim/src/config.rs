//! Typed configuration: `configure terminal` and what follows, plus a host's `ipconfig` settings.
//!
//! The terminal's place in the configuration is a short string the UI hands back with
//! every command: `config`, `if:<port>[,<port>...]` or `pool:<name>`; empty means not
//! configuring. Commands take effect at once. Each returns the whole changed device, so
//! the UI can store it as one undoable edit.
//!
//! `show running-config` prints these same commands, so its output can be pasted back.
//! Common long forms from networking courses (`ip route`, `ip helper-address`,
//! `default-router`, ...) work too.

use crate::cli::{cmd, Output};
use crate::dhcp::pool_name;
use crate::ip::{mask, mask_str, net_of, parse_ip, same_net, to_ip};
use crate::{port_label, ports, split_key, Device, Iface, Kind, Pool, PortMode, Route, Sim};

type Res<T> = Result<T, String>;

const GLOBAL_ROUTER: &[(&str, &str)] = &[
    ("interface <name>", "configure an interface, e.g. gi0/0, or gi0/0.10 for VLAN 10"),
    ("no interface <name>", "remove a sub-interface"),
    ("route <network> <mask> via <next hop>", "add a static route (no route ... removes it)"),
    ("dhcp pool <name>", "configure a DHCP pool (no dhcp pool ... removes it)"),
    ("hostname <name>", "rename this router"),
];
const GLOBAL_SWITCH: &[(&str, &str)] = &[
    ("interface <port>", "configure a port, e.g. interface port 1"),
    ("interface range <ports>", "configure several, e.g. interface range 1-4,8"),
    ("hostname <name>", "rename this switch"),
];
const IF_ROUTER: &[(&str, &str)] = &[
    ("ip address <ip> <mask>", "set the address (no ip address removes it)"),
    ("vlan <number>", "sub-interface: the VLAN tag it uses"),
    ("dhcp helper <ip>", "pass DHCP requests on to a server (no dhcp helper stops)"),
    ("shutdown / no shutdown", "turn the interface off or on"),
];
const IF_SWITCH: &[(&str, &str)] = &[
    ("switchport mode access|trunk", "one VLAN, or several with tags"),
    ("switchport access vlan <number>", "the access port's VLAN"),
    ("switchport trunk allowed vlan <list|all>", "VLANs a trunk carries, e.g. 10,20-25"),
    ("switchport trunk native vlan <number>", "the trunk's untagged VLAN"),
    ("shutdown / no shutdown", "turn the port off or on"),
];
const POOL: &[(&str, &str)] = &[
    ("network <network> <mask>", "the network this pool serves"),
    ("range <first> <last>", "addresses to hand out (no range means all)"),
    ("gateway <ip>", "the default gateway to hand out"),
    ("dns <ip>", "the DNS server to hand out"),
];

/// The session's mode, or the nearest one that still exists on the device.
pub fn current_mode(d: &Device, mode: &str) -> String {
    if d.kind.is_host() || mode.is_empty() {
        return String::new();
    }
    let ok = match mode.split_once(':') {
        Some(("if", keys)) => keys.split(',').all(|k| d.ifaces.contains_key(k)),
        Some(("pool", name)) => d.pools.iter().any(|p| pool_name(p) == name),
        _ => false,
    };
    if ok { mode.into() } else { "config".into() }
}

/// Is this the first word of a configuration command? Used to point people to configure mode.
pub fn is_config_word(d: &Device, w: &str) -> bool {
    const WORDS: &[&str] = &["interface", "ip", "no", "hostname", "route", "dhcp", "vlan", "switchport", "shutdown", "encapsulation", "network"];
    !d.kind.is_host() && WORDS.contains(&w.to_ascii_lowercase().as_str())
}

pub fn help(d: &Device, mode: &str, o: &mut Output) {
    let router = d.kind == Kind::Router;
    let global = if router { GLOBAL_ROUTER } else { GLOBAL_SWITCH };
    let here = match mode.split_once(':') {
        Some(("if", _)) if router => IF_ROUTER,
        Some(("if", _)) => IF_SWITCH,
        Some(_) => POOL,
        None => &[],
    };
    let print = |title: String, list: &[(&str, &str)], o: &mut Output| {
        o.say("head", title);
        let w = list.iter().map(|h| h.0.len()).max().unwrap_or(0);
        for (c, what) in list {
            o.out(format!("  {c:<w$}   {what}"));
        }
    };
    if let Some((kind, what)) = mode.split_once(':') {
        let what = if kind == "if" { what.split(',').map(|k| port_label(d.kind, k)).collect::<Vec<_>>().join(", ") } else { format!("pool {what}") };
        print(format!("Settings for {what}:"), here, o);
    }
    print(format!("Configuration of {}:", d.name), global, o);
    o.out("  exit   go back one level");
    o.out("  end    stop configuring");
    o.say("hint", "Changes apply at once. Show and ping commands work here too. Undo works on the canvas.");
}

/// Run `t` if it is a configuration command. Returns false to let the normal commands have it.
pub fn run(sim: &Sim, d: &Device, mode: &str, t: &[&str], o: &mut Output) -> bool {
    if d.kind.is_host() {
        return false;
    }
    if (cmd(t, "write").is_some() && t[0].len() > 1) || cmd(t, "copy running-config").is_some() {
        o.say("hint", "Nothing to do: changes apply at once and stay with the network. Save the file from the File menu.");
        return true;
    }
    if t[0].len() >= 4 && cmd(t, "configure").is_some() {
        if mode.is_empty() {
            o.mode = Some("config".into());
            o.say("hint", "Configuring. Type help for commands, end when you are done.");
        }
        return true;
    }
    if mode.is_empty() {
        // Real gear needs these; here there is nothing to unlock.
        return t.len() == 1 && ["enable", "en", "disable", "exit", "end"].contains(&t[0].to_ascii_lowercase().as_str());
    }
    if t.len() == 1 && t[0].eq_ignore_ascii_case("end") {
        o.mode = Some(String::new());
        return true;
    }
    if t.len() == 1 && t[0].len() > 1 && cmd(t, "exit").is_some() {
        o.mode = Some(if mode == "config" { String::new() } else { "config".into() });
        return true;
    }

    let mut e = Edit { sim, d: d.clone(), notes: vec![], mode: None };
    let done = match mode.split_once(':') {
        Some(("if", keys)) => {
            let keys: Vec<String> = keys.split(',').map(String::from).collect();
            if d.kind == Kind::Router { e.router_iface(&keys[0], t) } else { e.switch_ports(&keys, t) }
        }
        Some((_, name)) => e.pool(name, t),
        None => None,
    };
    match done.or_else(|| e.global(t)) {
        None => false,
        Some(Err(why)) => {
            o.say("bad", why);
            true
        }
        Some(Ok(())) => {
            e.notes.iter().for_each(|n| o.say("hint", n.clone()));
            if e.d != *d {
                o.device = Some(e.d);
            }
            if e.mode.is_some() {
                o.mode = e.mode;
            }
            true
        }
    }
}

/// A device being changed. Every method returns None when the words are not one of its commands.
struct Edit<'s, 'n> {
    sim: &'s Sim<'n>,
    d: Device,
    notes: Vec<String>,
    mode: Option<String>,
}

type Done = Option<Res<()>>;

/// `no <command>`: the words after `no`, and whether it was there.
fn negated<'t, 'a>(t: &'t [&'a str]) -> (&'t [&'a str], bool) {
    if t[0].eq_ignore_ascii_case("no") { (&t[1..], true) } else { (t, false) }
}

impl Edit<'_, '_> {
    fn global(&mut self, t: &[&str]) -> Done {
        let router = self.d.kind == Kind::Router;
        let (t, no) = negated(t);
        if let Some(rest) = cmd(t, "interface") {
            return Some(self.interface(rest, no));
        }
        if t.first().is_some_and(|w| w.len() >= 4) {
            if let Some(rest) = cmd(t, "hostname").filter(|r| !no && !r.is_empty()) {
                self.d.name = rest.join(" ");
                return Some(Ok(()));
            }
        }
        if router {
            if let Some(rest) = cmd(t, "ip route").or_else(|| cmd(t, "route")) {
                return Some(self.route(rest, no));
            }
            if cmd(t, "ip dhcp excluded-address").is_some() {
                return Some(Err("Excluded addresses are not supported here. Use range <first> <last> inside the pool.".into()));
            }
            if let Some(rest) = cmd(t, "ip dhcp pool").or_else(|| cmd(t, "dhcp pool")) {
                return Some(self.dhcp_pool(rest, no));
            }
        } else if cmd(t, "vlan").is_some() {
            self.notes.push("VLANs need no setup here: one exists as soon as a port uses it. Set a port's VLAN with switchport access vlan.".into());
            return Some(Ok(()));
        }
        None
    }

    fn interface(&mut self, rest: &[&str], no: bool) -> Res<()> {
        if self.d.kind == Kind::Switch {
            if rest.first().is_some_and(|w| w.to_ascii_lowercase().starts_with("vlan")) {
                return Err("Switches have no address of their own here, so there are no VLAN interfaces.".into());
            }
            if no {
                return Err("Ports cannot be removed. Use shutdown to turn one off.".into());
            }
            let keys = switch_keys(rest)?;
            self.mode = Some(format!("if:{}", keys.join(",")));
            return Ok(());
        }
        let key = router_key(rest)?;
        let (_, sub) = split_key(&key);
        if no {
            if sub.is_none() {
                return Err("Only sub-interfaces can be removed. Use shutdown to turn an interface off.".into());
            }
            self.d.ifaces.remove(&key).ok_or(format!("There is no {}", port_label(Kind::Router, &key)))?;
            self.mode = Some("config".into());
            return Ok(());
        }
        if let Some(n) = sub.filter(|_| !self.d.ifaces.contains_key(&key)) {
            let vlan = vlan(n)?;
            self.d.ifaces.insert(key.clone(), Iface { vlan, ..Default::default() });
            self.notes.push(format!("New sub-interface for VLAN {vlan}."));
        }
        self.mode = Some(format!("if:{key}"));
        Ok(())
    }

    fn route(&mut self, rest: &[&str], no: bool) -> Res<()> {
        let usage = "Use route <network> <mask> via <next hop>, e.g. route 10.0.2.0 255.255.255.0 via 10.0.1.2";
        let (net, prefix, rest) = addr_mask(rest, 0).map_err(|e| format!("{e}. {usage}"))?;
        let rest = if rest.first().is_some_and(|w| w.eq_ignore_ascii_case("via")) { &rest[1..] } else { rest };
        let base = net_of(&net, prefix);
        if base != format!("{net}/{prefix}") {
            return Err(format!("{net} is an address inside the network, not the network itself. Did you mean {}?", base.split('/').next().unwrap_or("")));
        }
        let same = |r: &Route| r.prefix == prefix && parse_ip(&r.net) == parse_ip(&net);
        if no {
            let via = rest.first().and_then(|v| parse_ip(v));
            let before = self.d.routes.len();
            self.d.routes.retain(|r| !(same(r) && (rest.is_empty() || parse_ip(&r.via) == via)));
            return if self.d.routes.len() < before { Ok(()) } else { Err(format!("There is no such route to {base}")) };
        }
        let via = match rest {
            [v] => ip(v)?,
            _ => return Err(usage.into()),
        };
        if !self.d.routes.iter().any(|r| same(r) && parse_ip(&r.via) == parse_ip(&via)) {
            self.d.routes.push(Route { net, prefix, via: via.clone() });
        }
        if !Sim::router_ifaces(&self.d).iter().any(|(_, f)| same_net(&f.ip, &via, f.prefix)) {
            self.notes.push(format!("{via} is not on any network this router is connected to yet, so the route will not work until it is."));
        }
        Ok(())
    }

    fn dhcp_pool(&mut self, rest: &[&str], no: bool) -> Res<()> {
        if rest.is_empty() {
            return Err("Give the pool a name, e.g. dhcp pool office".into());
        }
        let name = rest.join(" ");
        let there = self.d.pools.iter().any(|p| pool_name(p) == name);
        if no {
            self.d.pools.retain(|p| pool_name(p) != name);
            self.mode = Some("config".into());
            return if there { Ok(()) } else { Err(format!("There is no pool named {name}")) };
        }
        if !there {
            self.d.pools.push(Pool { name: name.clone(), prefix: 24, ..Default::default() });
            self.notes.push("New pool. Give it a network next, e.g. network 192.168.10.0 255.255.255.0".into());
        }
        self.mode = Some(format!("pool:{name}"));
        Ok(())
    }

    fn router_iface(&mut self, key: &str, t: &[&str]) -> Done {
        let (t, no) = negated(t);
        if let Some(rest) = cmd(t, "ip address") {
            return Some(self.router_address(key, rest, no));
        }
        if let Some(rest) = cmd(t, "ip helper-address").or_else(|| cmd(t, "dhcp helper")) {
            let helper = if no { Ok(String::new()) } else { one_ip(rest) };
            return Some(helper.map(|h| self.iface(key).helper = h));
        }
        if let Some(rest) = cmd(t, "encapsulation dot1q").or_else(|| cmd(t, "vlan")).filter(|_| !no) {
            if !key.contains('.') {
                return Some(Err("Only a sub-interface has a VLAN tag. Make one with, e.g., interface gi0/0.10".into()));
            }
            return Some(rest.first().ok_or("Give a VLAN number".to_string()).and_then(|v| vlan(v)).map(|v| self.iface(key).vlan = v));
        }
        self.shutdown(&[key.to_string()], t, no)
    }

    fn router_address(&mut self, key: &str, rest: &[&str], no: bool) -> Res<()> {
        if no {
            self.iface(key).ip.clear();
            return Ok(());
        }
        let (ip, prefix, rest) = addr_mask(rest, 8)?;
        if !rest.is_empty() {
            return Err("Use ip address <ip> <mask>".into());
        }
        usable(&ip, prefix)?;
        // Two interfaces on one network would leave the router unsure where to send things.
        let clash = Sim::router_ifaces(&self.d)
            .into_iter()
            .find(|(k, f)| k != key && same_net(&f.ip, &ip, f.prefix.min(prefix)))
            .map(|(k, f)| format!("{} overlaps with {}, which has {}/{}", net_of(&ip, prefix), port_label(Kind::Router, &k), f.ip.trim(), f.prefix));
        if let Some(why) = clash {
            return Err(why);
        }
        self.warn_duplicate(&ip);
        let f = self.iface(key);
        f.ip = ip;
        f.prefix = prefix;
        Ok(())
    }

    fn switch_ports(&mut self, keys: &[String], t: &[&str]) -> Done {
        let (t, no) = negated(t);
        let mut each = |f: &dyn Fn(&mut Iface)| keys.iter().for_each(|k| f(self.d.ifaces.entry(k.clone()).or_default()));
        if let Some(rest) = cmd(t, "switchport mode") {
            let word = rest.first().map(|w| w.to_ascii_lowercase()).unwrap_or_default();
            let mode = match word.as_str() {
                _ if no => PortMode::Access,
                w if !w.is_empty() && "access".starts_with(w) => PortMode::Access,
                w if !w.is_empty() && "trunk".starts_with(w) => PortMode::Trunk,
                _ => return Some(Err("The mode is access or trunk".into())),
            };
            each(&|f| f.mode = mode);
            return Some(Ok(()));
        }
        if let Some(rest) = cmd(t, "switchport access vlan") {
            let v = if no { Ok(1) } else { rest.first().ok_or("Give a VLAN number".into()).and_then(|v| vlan(v)) };
            let done = v.map(|v| each(&|f| f.vlan = v));
            if done.is_ok() && keys.iter().any(|k| self.d.ifaces[k].mode == PortMode::Trunk) {
                self.notes.push("This port is a trunk, so its access VLAN has no effect until you type switchport mode access.".into());
            }
            return Some(done);
        }
        if let Some(rest) = cmd(t, "switchport trunk native vlan") {
            let v = if no { Ok(1) } else { rest.first().ok_or("Give a VLAN number".into()).and_then(|v| vlan(v)) };
            return Some(v.map(|v| each(&|f| f.native = v)));
        }
        if let Some(rest) = cmd(t, "switchport trunk allowed vlan") {
            return Some(self.allowed(keys, rest, no));
        }
        self.shutdown(keys, t, no)
    }

    fn allowed(&mut self, keys: &[String], rest: &[&str], no: bool) -> Res<()> {
        let word = rest.first().map(|w| w.to_ascii_lowercase()).unwrap_or_default();
        if no || word == "all" {
            keys.iter().for_each(|k| self.iface(k).allowed.clear());
            return Ok(());
        }
        let (add, remove) = (word == "add", word == "remove");
        let list = numbers(&rest[usize::from(add || remove).min(rest.len())..].join(","), 4094)?;
        for k in keys {
            let f = self.iface(k);
            // An empty list stands for every VLAN.
            let mut now = match (add || remove, f.allowed.is_empty()) {
                (true, true) => (1..=4094).collect(),
                (true, false) => f.allowed.clone(),
                _ => vec![],
            };
            if remove {
                now.retain(|v| !list.contains(v));
            } else {
                now.extend(&list);
            }
            now.sort_unstable();
            now.dedup();
            if now.is_empty() {
                return Err("That would leave no VLANs on the trunk. Use shutdown to turn the port off.".into());
            }
            f.allowed = if now.len() == 4094 { vec![] } else { now };
        }
        Ok(())
    }

    fn shutdown(&mut self, keys: &[String], t: &[&str], no: bool) -> Done {
        // At least "shut", so that a bare "sh" is not taken for it.
        if t.len() != 1 || t[0].len() < 4 || cmd(t, "shutdown").is_none() {
            return None;
        }
        for k in keys {
            self.iface(k).shutdown = !no;
            if no && self.sim.link_at(&self.d.id, split_key(k).0).is_none() {
                self.notes.push(format!("{} is on, but it is not cabled.", port_label(self.d.kind, k)));
            }
        }
        Some(Ok(()))
    }

    fn pool(&mut self, name: &str, t: &[&str]) -> Done {
        let (t, no) = negated(t);
        let p = self.d.pools.iter_mut().find(|p| pool_name(p) == name)?;
        let ip_or_none = |rest: &[&str]| if no { Ok(String::new()) } else { one_ip(rest) };
        if let Some(rest) = cmd(t, "network").filter(|_| !no) {
            return Some(addr_mask(rest, 8).and_then(|(ip, prefix, _)| {
                if prefix > 30 {
                    return Err(format!("A /{prefix} network has no room for a pool"));
                }
                // An unnamed pool goes by its network, so keep the old label as its name.
                p.name = name.into();
                p.net = net_of(&ip, prefix).split('/').next().unwrap_or("").into();
                p.prefix = prefix;
                Ok(())
            }));
        }
        if let Some(rest) = cmd(t, "gateway").or_else(|| cmd(t, "default-router")) {
            return Some(ip_or_none(rest).map(|v| p.gateway = v));
        }
        if let Some(rest) = cmd(t, "dns-server") {
            return Some(ip_or_none(rest).map(|v| p.dns = v));
        }
        if let Some(rest) = cmd(t, "range") {
            if no {
                (p.start, p.end) = (String::new(), String::new());
                return Some(Ok(()));
            }
            // "-" stands for no limit, as show running-config prints it.
            let bound = |w: &str| if w == "-" { Ok(String::new()) } else { ip(w) };
            return Some(match rest {
                [a, b] => bound(a).and_then(|a| bound(b).map(|b| (a, b))).and_then(|(a, b)| {
                    if let (Some(x), Some(y)) = (parse_ip(&a), parse_ip(&b)) {
                        if x > y {
                            return Err("The first address comes after the last".into());
                        }
                    }
                    (p.start, p.end) = (a, b);
                    Ok(())
                }),
                _ => Err("Use range <first> <last>".into()),
            });
        }
        None
    }

    fn iface(&mut self, key: &str) -> &mut Iface {
        self.d.ifaces.entry(key.into()).or_default()
    }

    fn warn_duplicate(&mut self, ip: &str) {
        self.notes.extend(duplicate(self.sim, &self.d.id, ip));
    }
}

fn duplicate(sim: &Sim, me: &str, ip: &str) -> Option<String> {
    let other = sim.net().devices.iter().find(|d| d.id != me && d.ifaces.values().any(|f| parse_ip(&f.ip) == parse_ip(ip)))?;
    Some(format!("Careful: {} already uses {ip}. Two devices with one address confuse the network.", other.name))
}

/// `ipconfig <ip> <mask> [gateway]` on a PC or server.
pub fn set_host_address(sim: &Sim, d: &Device, rest: &[&str], o: &mut Output) {
    let set = || -> Res<Device> {
        let (ip_, prefix, rest) = addr_mask(rest, 8)?;
        usable(&ip_, prefix)?;
        let gw = match rest {
            [] => None,
            [g] => Some(ip(g)?),
            _ => return Err("Use ipconfig <ip> <mask> [gateway]".into()),
        };
        let mut n = d.clone();
        // Leaving DHCP: its gateway and DNS server go with it.
        if n.dhcp {
            n.gw.clear();
            n.dns.clear();
        }
        n.dhcp = false;
        let f = n.ifaces.entry("eth0".into()).or_default();
        f.ip = ip_;
        f.prefix = prefix;
        if let Some(g) = gw {
            n.gw = g;
        }
        Ok(n)
    };
    match set() {
        Err(e) => o.say("bad", e),
        Ok(n) => {
            let f = n.host_iface();
            o.say("ok", format!("Address set to {} {}{}.", f.ip, mask_str(f.prefix), if n.gw.is_empty() { String::new() } else { format!(", gateway {}", n.gw) }));
            if parse_ip(&n.gw).is_some() && !same_net(&n.gw, &f.ip, f.prefix) {
                o.say("hint", format!("The gateway {} is not in {}, so this device cannot reach it.", n.gw, net_of(&f.ip, f.prefix)));
            }
            if let Some(w) = duplicate(sim, &d.id, &f.ip) {
                o.say("hint", w);
            }
            o.device = Some(n);
        }
    }
}

/// `ipconfig /dns <ip>`
pub fn set_host_dns(d: &Device, rest: &[&str], o: &mut Output) {
    match one_ip(rest) {
        Err(e) => o.say("bad", e),
        Ok(v) => {
            o.say("ok", format!("DNS server set to {v}."));
            o.device = Some(Device { dns: v, ..d.clone() });
        }
    }
}

/* ---------- reading words ---------- */

/// An address written the plain way: `10.0.0.02` becomes `10.0.0.2`.
fn ip(w: &str) -> Res<String> {
    parse_ip(w).map(to_ip).ok_or(format!("{w} is not a valid IP address"))
}

fn one_ip(rest: &[&str]) -> Res<String> {
    match rest {
        [w] => ip(w),
        _ => Err("Give one IP address".into()),
    }
}

fn vlan(w: &str) -> Res<u16> {
    w.parse().ok().filter(|v| (1..=4094).contains(v)).ok_or(format!("{w} is not a VLAN number (1 to 4094)"))
}

/// `10.0.0.1/24 ...` or `10.0.0.1 255.255.255.0 ...`. Prefixes shorter than `min` are refused.
fn addr_mask<'t, 'a>(t: &'t [&'a str], min: u8) -> Res<(String, u8, &'t [&'a str])> {
    let Some(first) = t.first() else { return Err("Give an address and a mask".into()) };
    let (a, prefix, rest) = if let Some((a, p)) = first.split_once('/') {
        (a, p.parse().ok().filter(|p| *p <= 32).ok_or(format!("/{p} is not a valid mask"))?, &t[1..])
    } else {
        ip(first)?;
        let m = t.get(1).ok_or(format!("Add a mask, e.g. {first} 255.255.255.0"))?;
        let n = parse_ip(m).ok_or(format!("{m} is not a valid mask"))?;
        let p = n.leading_ones() as u8;
        if mask(p) != n {
            return Err(format!("{m} is not a valid mask"));
        }
        (*first, p, &t[2..])
    };
    if prefix < min {
        return Err(format!("The mask must be /{min} or longer"));
    }
    Ok((ip(a)?, prefix, rest))
}

/// Refuse the first and last address of a network, which no device can use.
fn usable(ip: &str, prefix: u8) -> Res<()> {
    let n = parse_ip(ip).unwrap_or(0);
    if prefix < 31 && n & !mask(prefix) == 0 {
        return Err(format!("{ip} is the address of the network itself. Pick one inside it."));
    }
    if prefix < 31 && n | mask(prefix) == u32::MAX {
        return Err(format!("{ip} is the broadcast address of {}. Pick another one.", net_of(ip, prefix)));
    }
    Ok(())
}

/// `10,20-25` as numbers from 1 to `max`.
fn numbers(s: &str, max: u16) -> Res<Vec<u16>> {
    let one = |w: &str| w.trim().parse::<u16>().ok().filter(|v| (1..=max).contains(v)).ok_or(format!("{} is not a number from 1 to {max}", if w.is_empty() { "That" } else { w }));
    let mut v = vec![];
    for part in s.split(',').filter(|p| !p.trim().is_empty()) {
        match part.split_once('-') {
            Some((a, b)) => v.extend(one(a)?..=one(b)?),
            None => v.push(one(part)?),
        }
    }
    v.sort_unstable();
    v.dedup();
    if v.is_empty() { Err(format!("Give numbers from 1 to {max}, e.g. 1-4,8")) } else { Ok(v) }
}

/// Switch ports: `port 1`, `p1`, `1`, `fa0/1`, or `range 1-4,8`.
fn switch_keys(rest: &[&str]) -> Res<Vec<String>> {
    let range = rest.first().is_some_and(|w| w.eq_ignore_ascii_case("range"));
    let words = rest[usize::from(range)..].concat().to_ascii_lowercase();
    let list = words.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let list = list.strip_prefix("0/").unwrap_or(list);
    let n = ports(Kind::Switch).len() as u16;
    let v = numbers(list, n).map_err(|e| format!("{e}. Ports are named like port 1"))?;
    if v.len() > 1 && !range {
        return Err("Use interface range to configure several ports at once".into());
    }
    Ok(v.iter().map(|p| format!("p{p}")).collect())
}

/// Router interfaces: `gi0/1`, `g0/1`, `GigabitEthernet 0/1`, with `.10` for a sub-interface.
fn router_key(rest: &[&str]) -> Res<String> {
    let all = rest.concat().to_ascii_lowercase();
    let bad = || format!("There is no interface {}. They are gi0/0 to gi0/3, and gi0/0.10 is a sub-interface", rest.join(" "));
    let digits = all.find(|c: char| c.is_ascii_digit()).ok_or_else(bad)?;
    let (word, num) = all.split_at(digits);
    if !"gigabitethernet".starts_with(word) || word.is_empty() {
        return Err(bad());
    }
    let (port, sub) = split_key(num.strip_prefix("0/").ok_or_else(bad)?);
    let key = format!("g{port}");
    if !ports(Kind::Router).contains(&key) {
        return Err(bad());
    }
    Ok(match sub {
        Some(s) => format!("{key}.{}", vlan(s)?),
        None => key,
    })
}

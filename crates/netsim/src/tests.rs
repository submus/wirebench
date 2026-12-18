use super::*;

/// Small builder so tests read like the topology they describe.
pub(crate) struct B {
    pub(crate) net: Network,
}
impl B {
    pub(crate) fn new() -> Self {
        Self { net: Network::default() }
    }
    pub(crate) fn dev(&mut self, id: &str, kind: Kind, ips: &[(&str, &str, u8)], gw: &str) -> &mut Self {
        let mut ifaces: HashMap<String, Iface> = ports(kind).into_iter().map(|p| (p, Iface { ip: String::new(), prefix: 24 })).collect();
        for (p, ip, pf) in ips {
            ifaces.insert((*p).into(), Iface { ip: (*ip).into(), prefix: *pf });
        }
        self.net.devices.push(Device { id: id.into(), kind, name: id.into(), ifaces, gw: gw.into(), routes: vec![] });
        self
    }
    pub(crate) fn route(&mut self, id: &str, net: &str, prefix: u8, via: &str) -> &mut Self {
        let d = self.net.devices.iter_mut().find(|d| d.id == id).unwrap();
        d.routes.push(Route { net: net.into(), prefix, via: via.into() });
        self
    }
    /// Cable using the first free port on each side, like the UI does.
    pub(crate) fn link(&mut self, a: &str, b: &str) -> &mut Self {
        let free = |net: &Network, id: &str| {
            let d = net.devices.iter().find(|d| d.id == id).unwrap();
            ports(d.kind)
                .into_iter()
                .find(|p| !net.links.iter().any(|l| (l.a.dev == id && &l.a.port == p) || (l.b.dev == id && &l.b.port == p)))
                .unwrap()
        };
        let (pa, pb) = (free(&self.net, a), free(&self.net, b));
        let id = format!("{a}-{b}");
        self.net.links.push(Link { id, a: End { dev: a.into(), port: pa }, b: End { dev: b.into(), port: pb } });
        self
    }
}

/// The app's "Load example" network: two /24s joined by R1. PC4 has no gateway on purpose.
pub(crate) fn example() -> Network {
    let mut b = B::new();
    b.dev("PC1", Kind::Pc, &[("eth0", "192.168.1.10", 24)], "192.168.1.1")
        .dev("PC2", Kind::Pc, &[("eth0", "192.168.1.11", 24)], "192.168.1.1")
        .dev("SW1", Kind::Switch, &[], "")
        .dev("R1", Kind::Router, &[("g0", "192.168.1.1", 24), ("g1", "10.0.0.1", 24)], "")
        .dev("SW2", Kind::Switch, &[], "")
        .dev("PC3", Kind::Pc, &[("eth0", "10.0.0.10", 24)], "10.0.0.1")
        .dev("PC4", Kind::Pc, &[("eth0", "10.0.0.11", 24)], "")
        .link("PC1", "SW1")
        .link("PC2", "SW1")
        .link("SW1", "R1")
        .link("R1", "SW2")
        .link("SW2", "PC3")
        .link("SW2", "PC4");
    b.net
}

#[test]
fn same_subnet_through_switch() {
    let r = ping(&example(), "PC1", "192.168.1.11");
    assert!(r.ok);
    assert_eq!(r.request.path, ["PC1", "SW1", "PC2"]);
    assert_eq!(r.reply.unwrap().path, ["PC2", "SW1", "PC1"]);
    assert_eq!(r.routers_crossed, 0);
}

#[test]
fn across_router() {
    let r = ping(&example(), "PC1", "10.0.0.10");
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.request.path, ["PC1", "SW1", "R1", "SW2", "PC3"]);
    assert_eq!(r.reply.unwrap().path, ["PC3", "SW2", "R1", "SW1", "PC1"]);
    assert_eq!(r.routers_crossed, 1);
}

#[test]
fn reply_fails_without_gateway() {
    let r = ping(&example(), "PC1", "10.0.0.11");
    assert!(!r.ok);
    assert!(r.request.ok);
    let reply = r.reply.unwrap();
    assert_eq!(reply.at.as_deref(), Some("PC4"));
    assert!(r.message.contains("no default gateway"), "{}", r.message);
}

#[test]
fn unknown_host_on_remote_net() {
    let r = ping(&example(), "PC1", "10.0.0.99");
    assert!(!r.ok);
    assert_eq!(r.request.path, ["PC1", "SW1", "R1"]);
    assert_eq!(r.request.at.as_deref(), Some("R1"));
}

#[test]
fn ping_router_interface_and_from_router() {
    let n = example();
    let r = ping(&n, "PC1", "192.168.1.1");
    assert!(r.ok);
    assert_eq!(r.routers_crossed, 0);
    let r = ping(&n, "R1", "10.0.0.10");
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.request.path, ["R1", "SW2", "PC3"]);
}

#[test]
fn unplugged_and_unconfigured() {
    let mut b = B::new();
    b.dev("A", Kind::Pc, &[("eth0", "10.0.0.1", 24)], "").dev("Z", Kind::Pc, &[], "");
    let r = ping(&b.net, "A", "10.0.0.2");
    assert!(r.message.contains("not cabled"), "{}", r.message);
    let r = ping(&b.net, "Z", "10.0.0.1");
    assert!(r.message.contains("no IP address"), "{}", r.message);
    let r = ping(&b.net, "A", "nope");
    assert!(r.message.contains("not a valid IP"));
}

#[test]
fn static_routes_between_two_routers() {
    let mut b = B::new();
    b.dev("PC1", Kind::Pc, &[("eth0", "192.168.1.10", 24)], "192.168.1.1")
        .dev("R1", Kind::Router, &[("g0", "192.168.1.1", 24), ("g1", "172.16.0.1", 30)], "")
        .dev("R2", Kind::Router, &[("g0", "172.16.0.2", 30), ("g1", "10.0.2.1", 24)], "")
        .dev("PC2", Kind::Pc, &[("eth0", "10.0.2.10", 24)], "10.0.2.1")
        .link("PC1", "R1")
        .link("R1", "R2")
        .link("R2", "PC2");
    let r = ping(&b.net, "PC1", "10.0.2.10");
    assert!(!r.ok);
    assert!(r.message.contains("R1 has no route"), "{}", r.message);

    b.route("R1", "10.0.2.0", 24, "172.16.0.2");
    let r = ping(&b.net, "PC1", "10.0.2.10");
    assert!(!r.ok, "reply needs a route back");
    assert!(r.message.contains("R2 has no route"), "{}", r.message);

    b.route("R2", "0.0.0.0", 0, "172.16.0.1");
    let r = ping(&b.net, "PC1", "10.0.2.10");
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.request.path, ["PC1", "R1", "R2", "PC2"]);
    assert_eq!(r.routers_crossed, 2);
}

#[test]
fn routing_loop_hits_ttl() {
    let mut b = B::new();
    b.dev("PC1", Kind::Pc, &[("eth0", "192.168.1.10", 24)], "192.168.1.1")
        .dev("R1", Kind::Router, &[("g0", "192.168.1.1", 24), ("g1", "172.16.0.1", 30)], "")
        .dev("R2", Kind::Router, &[("g0", "172.16.0.2", 30)], "")
        .link("PC1", "R1")
        .link("R1", "R2")
        .route("R1", "8.8.8.0", 24, "172.16.0.2")
        .route("R2", "0.0.0.0", 0, "172.16.0.1");
    let r = ping(&b.net, "PC1", "8.8.8.8");
    assert!(r.message.contains("TTL"), "{}", r.message);
}

#[test]
fn switch_loops_do_not_hang() {
    let mut b = B::new();
    b.dev("A", Kind::Pc, &[("eth0", "10.0.0.1", 24)], "")
        .dev("B", Kind::Pc, &[("eth0", "10.0.0.2", 24)], "")
        .dev("S1", Kind::Switch, &[], "")
        .dev("S2", Kind::Switch, &[], "")
        .link("A", "S1")
        .link("S1", "S2")
        .link("S2", "S1")
        .link("S2", "B");
    let r = ping(&b.net, "A", "10.0.0.2");
    assert!(r.ok);
    assert_eq!(r.request.path, ["A", "S1", "S2", "B"]);
}

#[test]
fn reads_ui_json() {
    // Shape the UI sends: extra fields like x/y and seq are ignored.
    let json = r#"{"devices":[
        {"id":"a","type":"pc","name":"PC-1","x":0,"y":0,"ifaces":{"eth0":{"ip":"10.0.0.1","prefix":24}},"gw":"","routes":[]},
        {"id":"b","type":"pc","name":"PC-2","x":9,"y":9,"ifaces":{"eth0":{"ip":"10.0.0.2","prefix":24}},"gw":"","routes":[]}],
      "links":[{"id":"l","a":{"dev":"a","port":"eth0"},"b":{"dev":"b","port":"eth0"}}],"seq":{"pc":2}}"#;
    let n: Network = serde_json::from_str(json).unwrap();
    let r = ping(&n, "a", "10.0.0.2");
    assert!(r.ok);
    let out = serde_json::to_value(&r).unwrap();
    assert_eq!(out["routersCrossed"], 0);
    assert_eq!(out["request"]["path"][1], "b");
}

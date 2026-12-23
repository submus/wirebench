//! Typed configuration, the ARP and MAC tables, and which cable a packet really uses.
use super::*;
use crate::cli::{Output, Session};
use crate::services_tests::campus;
use crate::tables::mac_of;

/// A terminal: runs lines on one device and stores what they change, like the UI does.
struct Term {
    net: Network,
    s: Session,
}
impl Term {
    fn new(net: Network) -> Self {
        Self { net, s: Session::default() }
    }
    fn run(&mut self, dev: &str, line: &str) -> Output {
        let o = run_command(&self.net, dev, line, &self.s);
        if let Some(d) = &o.device {
            *self.net.devices.iter_mut().find(|x| x.id == dev).unwrap() = d.clone();
        }
        if let Some(m) = &o.mode {
            self.s.mode = m.clone();
        }
        if let Some(t) = &o.tables {
            self.s.tables = t.clone();
        }
        o
    }
    /// Run every line and fail on the first complaint.
    fn all(&mut self, dev: &str, lines: &str) {
        for l in lines.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let o = self.run(dev, l);
            assert!(!o.lines.iter().any(|x| x.cls == "bad"), "{l}: {}", text(&o));
        }
    }
    fn bad(&mut self, dev: &str, line: &str) -> String {
        let o = self.run(dev, line);
        assert!(o.lines.iter().any(|x| x.cls == "bad") && o.device.is_none(), "{line} should fail: {}", text(&o));
        text(&o)
    }
    fn dev(&self, id: &str) -> &Device {
        self.net.devices.iter().find(|d| d.id == id).unwrap()
    }
}
fn text(o: &Output) -> String {
    o.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
}
fn blank(kinds: &[(&str, Kind)], cables: &[(&str, &str, &str, &str)]) -> Network {
    Network {
        devices: kinds.iter().map(|(id, k)| Device::new(id, *k, id)).collect(),
        links: cables
            .iter()
            .map(|(a, ap, b, bp)| Link { id: format!("{a}{ap}-{b}{bp}"), a: End { dev: a.to_string(), port: ap.to_string() }, b: End { dev: b.to_string(), port: bp.to_string() } })
            .collect(),
    }
}

#[test]
fn two_routers_configured_only_by_typing() {
    let mut t = Term::new(blank(
        &[("PC1", Kind::Pc), ("PC2", Kind::Pc), ("R1", Kind::Router), ("R2", Kind::Router)],
        &[("PC1", "eth0", "R1", "g0"), ("R1", "g1", "R2", "g1"), ("R2", "g0", "PC2", "eth0")],
    ));
    t.all("PC1", "ipconfig 10.0.1.10 255.255.255.0 10.0.1.1");
    t.all("PC2", "ipconfig 10.0.2.10/24 10.0.2.1");
    t.all("R1", "enable\nconf t\nint gi0/0\nip address 10.0.1.1 255.255.255.0\nno shut\ninterface GigabitEthernet 0/1\nip add 10.0.12.1/30\nexit\nip route 10.0.2.0 255.255.255.0 10.0.12.2\nend");
    assert!(!ping(&t.net, "PC1", "10.0.2.10").ok);
    t.all("R2", "configure terminal\ninterface gi0/0\nip address 10.0.2.1 255.255.255.0\ninterface gi0/1\nip address 10.0.12.2 255.255.255.252\nroute 10.0.1.0/24 via 10.0.12.1\nend");
    let r = ping(&t.net, "PC1", "10.0.2.10");
    assert!(r.ok, "{}", r.message);
    assert_eq!(t.s.mode, "");
}

#[test]
fn vlans_trunk_and_dhcp_configured_only_by_typing() {
    let mut t = Term::new(blank(
        &[("A", Kind::Pc), ("B", Kind::Pc), ("SW", Kind::Switch), ("R", Kind::Router)],
        &[("A", "eth0", "SW", "p1"), ("B", "eth0", "SW", "p2"), ("SW", "p8", "R", "g0")],
    ));
    t.all("SW", "conf t\ninterface port 1\nswitchport access vlan 10\nint fa0/2\nsw acc vl 20\nint p8\nsw mode trunk\nsw trunk allowed vlan 10,20\nend");
    t.all("R", "conf t\nint gi0/0.10\nip address 192.168.10.1 255.255.255.0\nint gi0/0.20\nencapsulation dot1q 20\nip address 192.168.20.1 255.255.255.0\nip dhcp pool staff\nnetwork 192.168.10.0 255.255.255.0\ndefault-router 192.168.10.1\nend");
    t.all("B", "ipconfig 192.168.20.5 255.255.255.0 192.168.20.1");
    let lease = t.run("A", "ipconfig /renew").lease.expect("A gets an address");
    assert_eq!((lease.ip.as_str(), lease.gateway.as_str()), ("192.168.10.2", "192.168.10.1"));
    assert!(ping(&t.net, "B", "192.168.10.1").ok);
}

#[test]
fn running_config_can_be_pasted_back() {
    let n = campus();
    for (id, kind) in [("R1", Kind::Router), ("SW", Kind::Switch)] {
        let mut t = Term::new(n.clone());
        let config = text(&t.run(id, "show running-config"));
        let want = t.dev(id).clone();
        // Start from a factory-fresh device in the same place.
        *t.net.devices.iter_mut().find(|d| d.id == id).unwrap() = Device::new(id, kind, "fresh");
        t.all(id, &format!("configure terminal\n{config}\nend"));
        assert_eq!(*t.dev(id), want, "{config}");
    }
}

#[test]
fn mistakes_explain_themselves_and_change_nothing() {
    let mut t = Term::new(campus());
    assert!(t.bad("R1", "interface gi0/1") .contains("configure terminal"));
    t.all("R1", "conf t\ninterface gi0/2");
    for (line, why) in [
        ("ip address 10.0.0.7 255.255.255.0", "overlaps"),
        ("ip address 172.16.0.0 255.255.255.0", "network itself"),
        ("ip address 172.16.0.255 255.255.255.0", "broadcast"),
        ("ip address 172.16.0.1 255.0.255.0", "not a valid mask"),
        ("ip address 172.16.0.1", "Add a mask"),
        ("ip address 999.1.1.1 255.0.0.0", "not a valid IP"),
        ("vlan 10", "sub-interface"),
        ("interface gi0/9", "no interface"),
        ("interface gi0/0.5000", "not a VLAN"),
        ("no interface gi0/2", "shutdown"),
        ("ip route 10.0.2.5 255.255.255.0 10.0.0.9", "Did you mean 10.0.2.0"),
        ("no route 9.9.9.0/24", "no such route"),
    ] {
        let said = t.bad("R1", line);
        assert!(said.contains(why), "{line}: {said}");
    }
    t.s.mode.clear();
    t.all("SW", "conf t\ninterface range 1-2");
    for line in ["switchport access vlan 0", "switchport mode hybrid", "interface port 9", "interface 1-2", "interface vlan 1"] {
        t.bad("SW", line);
    }
    t.bad("A", "ipconfig 10.0.0.1");
    // A bare "sh" must never shut a port down.
    t.run("SW", "sh");
    assert_eq!(t.net.devices.iter().filter(|d| d.ifaces.values().any(|f| f.shutdown)).count(), 0);
}

#[test]
fn modes_help_and_do() {
    let mut t = Term::new(campus());
    t.all("R1", "conf t\ninterface gi0/0.10");
    assert_eq!(t.s.mode, "if:g0.10");
    assert!(text(&t.run("R1", "help")).contains("ip address"));
    assert!(text(&t.run("R1", "do show ip route")).contains("192.168.10.0/24"));
    assert!(text(&t.run("R1", "sh ip ro")).contains("192.168.10.0/24"));
    t.all("R1", "no interface gi0/0.10");
    assert!(!t.dev("R1").ifaces.contains_key("g0.10"));
    assert_eq!(t.s.mode, "config");
    // The interface being configured was removed on the canvas: fall back one level.
    t.s.mode = "if:g0.77".into();
    t.run("R1", "ip address 1.1.1.1 255.0.0.0");
    assert_eq!(t.s.mode, "config");
}

#[test]
fn trunk_vlan_lists_can_be_added_to_and_removed_from() {
    let mut t = Term::new(campus());
    t.all("SW", "conf t\nint p8\nsw trunk allowed vlan 10-12\nsw trunk allowed vlan add 20\nsw trunk allowed vlan remove 11");
    assert_eq!(t.dev("SW").ifaces["p8"].allowed, [10, 12, 20]);
    t.all("SW", "sw trunk allowed vlan all\nsw trunk allowed vlan remove 20");
    assert!(!ping(&t.net, "B", "192.168.20.1").ok);
    assert!(ping(&t.net, "A", "192.168.10.1").ok);
    t.all("SW", "sw trunk allowed vlan add 20");
    assert!(t.dev("SW").ifaces["p8"].allowed.is_empty());
}

#[test]
fn tables_learn_from_a_ping_and_forget_what_changed() {
    let mut t = Term::new(campus());
    assert!(text(&t.run("A", "arp -a")).contains("empty"));
    assert!(text(&t.run("SW", "show mac address-table")).contains("empty"));
    t.run("A", "ping 192.168.20.11");

    // A only knows its gateway: B is on another network.
    let arp = &t.s.tables.arp;
    let ips = |d: &str| arp[d].iter().map(|e| e.ip.as_str()).collect::<Vec<_>>();
    assert_eq!(ips("A"), ["192.168.10.1"]);
    assert_eq!(ips("B"), ["192.168.20.1"]);
    assert_eq!(ips("R1"), ["192.168.10.11", "192.168.20.11"]);
    assert!(!arp.contains_key("C"));

    let mut mac: Vec<_> = t.s.tables.mac["SW"].iter().map(|e| (e.vlan, e.port.as_str(), e.mac.clone())).collect();
    mac.sort();
    let r1 = mac_of("R1", "g0");
    assert_eq!(mac, [(10, "p1", mac_of("A", "eth0")), (10, "p8", r1.clone()), (20, "p2", mac_of("B", "eth0")), (20, "p8", r1)]);

    // Turning B's port off drops what was learned there, and only that.
    t.all("SW", "conf t\nint p2\nshutdown\nend");
    let o = t.run("SW", "show mac address-table");
    assert!(text(&o).contains(&mac_of("A", "eth0")) && !text(&o).contains(&mac_of("B", "eth0")), "{}", text(&o));
    assert!(!text(&t.run("R1", "show arp")).contains("192.168.20.11"));

    t.run("A", "arp -d");
    assert!(text(&t.run("A", "arp -a")).contains("empty"));
    t.run("SW", "clear mac address-table");
    assert!(text(&t.run("SW", "sh mac add")).contains("empty"));
}

#[test]
fn a_failed_ping_still_teaches_the_switch_who_asked() {
    let mut t = Term::new(campus());
    t.run("A", "ping 192.168.10.99");
    assert_eq!(t.s.tables.mac["SW"].len(), 1);
    assert!(t.s.tables.arp.is_empty());
}

#[test]
fn relayed_dhcp_and_dns_fill_the_tables() {
    let mut t = Term::new(campus());
    t.run("B", "ipconfig /renew");
    assert!(t.s.tables.arp["R1"].iter().any(|e| e.ip == "10.0.0.53" && e.iface == "g1"));
    assert_eq!(t.s.tables.mac["SW"].len(), 2);
    let mut t = Term::new(campus());
    t.net.devices.iter_mut().find(|d| d.id == "A").unwrap().dns = "10.0.0.53".into();
    t.run("A", "nslookup web.lab");
    assert_eq!(t.s.tables.arp["A"][0].ip, "192.168.10.1");
}

#[test]
fn step_through_follows_the_cable_the_packet_really_used() {
    // One router, two cables to the same switch: one per VLAN.
    let mut t = Term::new(blank(
        &[("A", Kind::Pc), ("B", Kind::Pc), ("SW", Kind::Switch), ("R", Kind::Router)],
        &[("A", "eth0", "SW", "p1"), ("B", "eth0", "SW", "p2"), ("R", "g0", "SW", "p3"), ("R", "g1", "SW", "p4")],
    ));
    t.all("SW", "conf t\nint range 2,4\nsw acc vlan 20\nend");
    t.all("R", "conf t\nint gi0/0\nip add 10.0.0.1/24\nint gi0/1\nip add 10.0.1.1/24\nend");
    t.all("A", "ipconfig 10.0.0.5/24 10.0.0.1");
    t.all("B", "ipconfig 10.0.1.5/24 10.0.1.1");
    let w = walkthrough(&t.net, "A", "10.0.1.5");
    assert!(w.result.ok);
    let links: Vec<_> = w.steps.iter().filter_map(|s| s.link.as_deref()).collect();
    let there = ["Aeth0-SWp1", "Rg0-SWp3", "Rg1-SWp4", "Beth0-SWp2"];
    let back: Vec<_> = there.iter().rev().copied().collect();
    assert_eq!(links, [there.to_vec(), back].concat());
    assert_eq!(w.steps[3].in_port.as_deref(), Some("p4"));
}

#[test]
fn interfaces_that_are_down_do_not_answer() {
    let mut t = Term::new(campus());
    assert!(ping(&t.net, "A", "10.0.0.1").ok);
    t.all("R1", "conf t\nint gi0/1\nshutdown");
    let r = ping(&t.net, "A", "10.0.0.1");
    assert!(!r.ok && r.message.contains("shut down"), "{}", r.message);
    t.all("R1", "no shutdown");
    assert!(ping(&t.net, "A", "10.0.0.1").ok);
    t.net.links.retain(|l| l.a.dev != "R1");
    assert!(ping(&t.net, "A", "10.0.0.1").message.contains("down"));
}

//! VLANs, router on a stick, DHCP (direct and relayed), DNS and the terminal.
use super::*;

fn dev_mut<'a>(net: &'a mut Network, id: &str) -> &'a mut Device {
    net.devices.iter_mut().find(|d| d.id == id).unwrap()
}
fn port<'a>(net: &'a mut Network, id: &str, p: &str) -> &'a mut Iface {
    dev_mut(net, id).ifaces.entry(p.into()).or_default()
}
fn cable(net: &mut Network, a: (&str, &str), b: (&str, &str)) {
    let id = format!("{}{}-{}{}", a.0, a.1, b.0, b.1);
    net.links.push(Link { id, a: End { dev: a.0.into(), port: a.1.into() }, b: End { dev: b.0.into(), port: b.1.into() } });
}
fn host(net: &mut Network, id: &str, kind: Kind, ip: &str, gw: &str) {
    let mut d = Device::new(id, kind, id);
    d.ifaces.insert("eth0".into(), Iface::with_ip(ip, 24));
    d.gw = gw.into();
    net.devices.push(d);
}

/// One switch with VLAN 10 (A, C) and VLAN 20 (B), trunked to R1 (router on a stick).
/// R1 serves DHCP for VLAN 10 itself and relays VLAN 20 to SRV, which also runs DNS.
pub(crate) fn campus() -> Network {
    let mut n = Network::default();
    host(&mut n, "A", Kind::Pc, "192.168.10.11", "192.168.10.1");
    host(&mut n, "B", Kind::Pc, "192.168.20.11", "192.168.20.1");
    host(&mut n, "C", Kind::Pc, "192.168.10.12", "192.168.10.1");
    host(&mut n, "SRV", Kind::Server, "10.0.0.53", "10.0.0.1");
    n.devices.push(Device::new("SW", Kind::Switch, "SW"));
    n.devices.push(Device::new("R1", Kind::Router, "R1"));
    port(&mut n, "SW", "p1").vlan = 10;
    port(&mut n, "SW", "p2").vlan = 20;
    port(&mut n, "SW", "p3").vlan = 10;
    port(&mut n, "SW", "p8").mode = PortMode::Trunk;
    *port(&mut n, "R1", "g0.10") = Iface { vlan: 10, ..Iface::with_ip("192.168.10.1", 24) };
    *port(&mut n, "R1", "g0.20") = Iface { vlan: 20, helper: "10.0.0.53".into(), ..Iface::with_ip("192.168.20.1", 24) };
    *port(&mut n, "R1", "g1") = Iface::with_ip("10.0.0.1", 24);
    cable(&mut n, ("A", "eth0"), ("SW", "p1"));
    cable(&mut n, ("B", "eth0"), ("SW", "p2"));
    cable(&mut n, ("C", "eth0"), ("SW", "p3"));
    cable(&mut n, ("SW", "p8"), ("R1", "g0"));
    cable(&mut n, ("R1", "g1"), ("SRV", "eth0"));
    let r1 = dev_mut(&mut n, "R1");
    r1.pools.push(Pool { name: "VLAN10".into(), net: "192.168.10.0".into(), prefix: 24, start: "192.168.10.11".into(), end: "192.168.10.50".into(), gateway: "192.168.10.1".into(), dns: "10.0.0.53".into() });
    let srv = dev_mut(&mut n, "SRV");
    srv.pools.push(Pool { name: "VLAN20".into(), net: "192.168.20.0".into(), prefix: 24, gateway: "192.168.20.1".into(), dns: "10.0.0.53".into(), ..Default::default() });
    srv.records.push(DnsRecord { name: "web.lab".into(), ip: "10.0.0.53".into() });
    srv.records.push(DnsRecord { name: "printer.lab".into(), ip: "192.168.20.11".into() });
    n
}

#[test]
fn same_vlan_talks_other_vlan_needs_the_router() {
    let n = campus();
    let r = ping(&n, "A", "192.168.10.12");
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.request.path, ["A", "SW", "C"]);
    // Inter-VLAN: up the trunk to R1 and back down.
    let r = ping(&n, "A", "192.168.20.11");
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.request.path, ["A", "SW", "R1", "SW", "B"]);
    assert_eq!(r.routers_crossed, 1);
}

#[test]
fn vlans_split_one_subnet() {
    let mut n = campus();
    // Put B in A's subnet but leave it in VLAN 20: they share a subnet but not a VLAN.
    dev_mut(&mut n, "B").ifaces.get_mut("eth0").unwrap().ip = "192.168.10.99".into();
    let r = ping(&n, "A", "192.168.10.99");
    assert!(!r.ok);
    assert!(r.message.contains("VLAN"), "{}", r.message);
    port(&mut n, "SW", "p2").vlan = 10;
    assert!(ping(&n, "A", "192.168.10.99").ok);
}

#[test]
fn trunk_allowed_list_and_access_mode_matter() {
    let mut n = campus();
    port(&mut n, "SW", "p8").allowed = vec![10];
    assert!(ping(&n, "A", "192.168.10.1").ok);
    let r = ping(&n, "B", "192.168.20.1");
    assert!(!r.ok);
    assert!(r.message.contains("Gateway 192.168.20.1 is not reachable") || r.message.contains("No device"), "{}", r.message);
    // An access port toward the router sends untagged frames, which no sub-interface takes.
    let mut n = campus();
    port(&mut n, "SW", "p8").mode = PortMode::Access;
    assert!(!ping(&n, "A", "192.168.10.1").ok);
    // Native VLAN: untagged frames land on the physical interface.
    let mut n = campus();
    port(&mut n, "SW", "p8").native = 10;
    port(&mut n, "R1", "g0").ip = "192.168.10.1".into();
    dev_mut(&mut n, "R1").ifaces.remove("g0.10");
    assert!(ping(&n, "A", "192.168.20.11").ok);
}

#[test]
fn shutdown_interfaces_stop_traffic() {
    let mut n = campus();
    port(&mut n, "R1", "g0.20").shutdown = true;
    assert!(!ping(&n, "A", "192.168.20.11").ok);
    assert!(ping(&n, "A", "192.168.10.12").ok);
    let mut n = campus();
    port(&mut n, "R1", "g0").shutdown = true;
    assert!(!ping(&n, "A", "192.168.10.1").ok);
    let mut n = campus();
    port(&mut n, "SW", "p3").shutdown = true;
    assert!(!ping(&n, "A", "192.168.10.12").ok);
}

fn dhcp_client(n: &mut Network, id: &str) {
    let d = dev_mut(n, id);
    d.dhcp = true;
    d.ifaces.get_mut("eth0").unwrap().ip.clear();
    d.gw.clear();
}

#[test]
fn dhcp_from_router_pool_skips_used_addresses() {
    let mut n = campus();
    dhcp_client(&mut n, "A");
    let r = dhcp::request(&Sim::new(&n), "A");
    assert!(r.ok, "{}", r.message);
    let l = r.lease.unwrap();
    // .11 is the start of the range, but C has .12 and nobody has .11 now that A dropped it.
    assert_eq!(l.ip, "192.168.10.11");
    assert_eq!((l.gateway.as_str(), l.dns.as_str(), l.server.as_str()), ("192.168.10.1", "10.0.0.53", "R1"));
    assert_eq!(r.path, ["A", "SW", "R1"]);
    // Store A's lease, then C asks.
    dev_mut(&mut n, "A").ifaces.get_mut("eth0").unwrap().ip = l.ip.clone();
    dhcp_client(&mut n, "C");
    let l2 = dhcp::request(&Sim::new(&n), "C").lease.unwrap();
    assert_eq!(l2.ip, "192.168.10.12", "C dropped .12, so it is the first free address after A's .11");
    // Renewing keeps the address you have.
    dev_mut(&mut n, "C").ifaces.get_mut("eth0").unwrap().ip = "192.168.10.40".into();
    assert_eq!(dhcp::request(&Sim::new(&n), "C").lease.unwrap().ip, "192.168.10.40");
}

#[test]
fn dhcp_relay_to_a_server_on_another_network() {
    let mut n = campus();
    dhcp_client(&mut n, "B");
    let r = dhcp::request(&Sim::new(&n), "B");
    assert!(r.ok, "{}", r.message);
    let l = r.lease.unwrap();
    assert_eq!(l.ip, "192.168.20.2", "first free address in the whole subnet (.1 is the gateway)");
    assert_eq!(l.server, "SRV");
    assert_eq!(l.relay.as_deref(), Some("R1"));
    assert_eq!(r.path, ["B", "SW", "R1", "SRV"]);
    // Without the helper address nobody answers.
    port(&mut n, "R1", "g0.20").helper.clear();
    let r = dhcp::request(&Sim::new(&n), "B");
    assert!(!r.ok);
    assert!(r.message.contains("helper"), "{}", r.message);
    // With the helper but no route back from the server, the offer is lost.
    let mut n = campus();
    dhcp_client(&mut n, "B");
    dev_mut(&mut n, "SRV").gw.clear();
    let r = dhcp::request(&Sim::new(&n), "B");
    assert!(!r.ok);
    assert!(r.message.contains("cannot get back"), "{}", r.message);
}

#[test]
fn dns_lookups_travel_the_network() {
    let mut n = campus();
    dev_mut(&mut n, "A").dns = "10.0.0.53".into();
    let sim = Sim::new(&n);
    let r = dns::resolve(&sim, "A", "WEB.lab.");
    assert!(r.ok, "{:?}", r.reason);
    assert_eq!(r.ip.as_deref(), Some("10.0.0.53"));
    assert_eq!(r.path, ["A", "SW", "R1", "SRV"]);
    let r = dns::resolve(&sim, "A", "nope.lab");
    assert!(r.reason.unwrap().contains("no record"));
    let r = dns::resolve(&sim, "C", "web.lab");
    assert!(r.reason.unwrap().contains("no DNS server"));
    // DNS server unreachable.
    port(&mut n, "R1", "g1").shutdown = true;
    let r = dns::resolve(&Sim::new(&n), "A", "web.lab");
    assert!(r.reason.unwrap().contains("did not answer"));
}

fn text(o: &cli::Output) -> String {
    o.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[test]
fn terminal_on_a_pc() {
    let mut n = campus();
    dhcp_client(&mut n, "B");
    let o = run_command(&n, "B", "ipconfig /renew", &Default::default());
    let l = o.lease.clone().expect("lease");
    assert_eq!(o.anims[0].kind, "dhcp");
    // The UI stores the lease; then name lookups and pings work.
    let b = dev_mut(&mut n, "B");
    b.ifaces.get_mut("eth0").unwrap().ip = l.ip.clone();
    b.gw = l.gateway.clone();
    b.dns = l.dns.clone();
    let o = run_command(&n, "B", "ping web.lab", &Default::default());
    let t = text(&o);
    assert!(t.contains("Pinging web.lab [10.0.0.53]"), "{t}");
    assert!(t.contains("TTL=127"), "{t}");
    // The name lookup animates as before; the ping itself comes as a step-through walkthrough.
    assert_eq!(o.anims.iter().map(|a| a.kind).collect::<Vec<_>>(), ["dns"]);
    let w = o.walkthrough.as_ref().expect("ping returns its steps");
    assert!(w.result.ok);
    assert_eq!(w.steps.first().map(|s| s.at.as_str()), Some("B"));
    assert_eq!(w.steps.last().map(|s| s.action), Some(hops::Action::Deliver));
    let t = text(&run_command(&n, "B", "tracert 10.0.0.53", &Default::default()));
    assert!(t.contains("192.168.20.1") && t.contains("R1") && t.contains("Trace complete"), "{t}");
    let t = text(&run_command(&n, "B", "nslookup printer.lab", &Default::default()));
    assert!(t.contains("Address:  192.168.20.11"), "{t}");
    let t = text(&run_command(&n, "B", "ipconfig", &Default::default()));
    assert!(t.contains("DHCP") && t.contains("255.255.255.0"), "{t}");
    assert!(run_command(&n, "B", "ipconfig /release", &Default::default()).release);
    let t = text(&run_command(&n, "B", "frobnicate", &Default::default()));
    assert!(t.contains("Unknown command"), "{t}");
    assert!(run_command(&n, "B", "cls", &Default::default()).clear);
}

#[test]
fn ping_failures_explain_themselves() {
    let mut n = campus();
    dev_mut(&mut n, "SRV").gw.clear();
    let o = run_command(&n, "A", "ping 10.0.0.53", &Default::default());
    let t = text(&o);
    assert!(t.contains("Request timed out") && t.contains("could not get back"), "{t}");
    let o = run_command(&n, "A", "tracert 10.0.0.53", &Default::default());
    let t = text(&o);
    // R1 answers (it is on SRV's side and A's side), SRV cannot.
    assert!(t.contains("1   <1 ms   192.168.10.1"), "{t}");
    assert!(t.contains("2    *"), "{t}");
}

#[test]
fn terminal_on_router_and_switch() {
    let mut n = campus();
    dev_mut(&mut n, "R1").routes.push(Route { net: "0.0.0.0".into(), prefix: 0, via: "10.0.0.254".into() });
    let t = text(&run_command(&n, "R1", "sh ip ro", &Default::default()));
    assert!(t.contains("C    192.168.10.0/24") && t.contains("gi0/0.10") && t.contains("S*   0.0.0.0/0"), "{t}");
    let t = text(&run_command(&n, "R1", "show ip int brief", &Default::default()));
    assert!(t.contains("gi0/0.20") && t.contains("vlan 20 helper 10.0.0.53"), "{t}");
    let t = text(&run_command(&n, "R1", "show running-config", &Default::default()));
    assert!(t.contains("interface gi0/0.10\n  vlan 10\n  ip address 192.168.10.1 255.255.255.0"), "{t}");
    assert!(t.contains("dhcp pool VLAN10"), "{t}");
    let t = text(&run_command(&n, "R1", "ping 192.168.20.11", &Default::default()));
    assert!(t.contains("TTL=128"), "{t}");
    let t = text(&run_command(&n, "SW", "show vlan", &Default::default()));
    assert!(t.contains("10    1, 3") && t.contains("20    2"), "{t}");
    let t = text(&run_command(&n, "SW", "sh int trunk", &Default::default()));
    assert!(t.contains("port 8") && t.contains("all") && t.contains("R1"), "{t}");
    let t = text(&run_command(&n, "SW", "ping 1.2.3.4", &Default::default()));
    assert!(t.contains("no IP address"), "{t}");
    let t = text(&run_command(&n, "SW", "help", &Default::default()));
    assert!(t.contains("show vlan"), "{t}");
}

#[test]
fn lab_goals_for_dhcp_and_dns() {
    use lab::{check_goals, Goal};
    let goals: Vec<Goal> = serde_json::from_str(
        r#"[{"id":"d","text":"B uses DHCP","type":"dhcp","device":"B"},
            {"id":"r","text":"A can find web.lab","type":"resolve","from":"A","name":"web.lab","ip":"10.0.0.53"}]"#,
    )
    .unwrap();
    let mut n = campus();
    assert!(check_goals(&n, &goals).iter().all(|g| !g.ok));
    dhcp_client(&mut n, "B");
    let l = run_command(&n, "B", "ipconfig /renew", &Default::default()).lease.unwrap();
    dev_mut(&mut n, "B").ifaces.get_mut("eth0").unwrap().ip = l.ip;
    dev_mut(&mut n, "A").dns = "10.0.0.53".into();
    let r = check_goals(&n, &goals);
    assert!(r.iter().all(|g| g.ok), "{r:?}");
}

#[test]
fn old_saved_networks_still_load() {
    // v0.2 JSON: no VLAN, DHCP or DNS fields at all.
    let json = r#"{"devices":[{"id":"s","type":"switch","name":"SW","ifaces":{"p1":{"ip":"","prefix":24}},"gw":"","routes":[]}],"links":[]}"#;
    let n: Network = serde_json::from_str(json).unwrap();
    let f = &n.devices[0].ifaces["p1"];
    assert_eq!((f.mode, f.vlan, f.native, f.shutdown), (PortMode::Access, 1, 1, false));
}

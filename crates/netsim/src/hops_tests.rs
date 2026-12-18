use super::hops::{Action, Phase, START_TTL};
use super::tests::{example, B};
use super::*;

fn actions(w: &hops::Walkthrough) -> Vec<(Phase, Action, &str)> {
    w.steps.iter().map(|h| (h.phase, h.action, h.at.as_str())).collect()
}

#[test]
fn across_router_has_every_hop() {
    let net = example();
    let w = walkthrough(&net, "PC1", "10.0.0.10");
    assert!(w.result.ok);
    use Action::*;
    use Phase::*;
    assert_eq!(
        actions(&w),
        [
            (Request, Send, "PC1"),
            (Request, Forward, "SW1"),
            (Request, Route, "R1"),
            (Request, Forward, "SW2"),
            (Request, Deliver, "PC3"),
            (Reply, Send, "PC3"),
            (Reply, Forward, "SW2"),
            (Reply, Route, "R1"),
            (Reply, Forward, "SW1"),
            (Reply, Deliver, "PC1"),
        ]
    );
    // Every moving hop names the cable it travels on and where it goes next.
    for (h, next) in w.steps.iter().zip(w.steps.iter().skip(1)) {
        if h.phase == next.phase {
            assert_eq!(h.to.as_deref(), Some(next.at.as_str()));
            assert!(h.link.is_some());
            assert_eq!(next.in_port.is_some(), true);
        }
    }
    let send = &w.steps[0];
    assert_eq!((send.src_ip.as_str(), send.dst_ip.as_str()), ("192.168.1.10", "10.0.0.10"));
    assert!(send.summary.contains("gateway 192.168.1.1"), "{}", send.summary);
    let sw = &w.steps[1];
    assert_eq!(sw.layer, 2);
    assert!(sw.summary.contains("from port 1 out port 3"), "{}", sw.summary);
    let r = &w.steps[2];
    assert_eq!(r.ttl, START_TTL - 1);
    assert_eq!((r.in_port.as_deref(), r.out_port.as_deref()), (Some("g0"), Some("g1")));
    assert!(r.summary.contains("connected network 10.0.0.0/24"), "{}", r.summary);
    assert_eq!(w.steps[4].ttl, START_TTL - 1, "TTL stays lowered after the router");
    let reply = &w.steps[5];
    assert_eq!((reply.src_ip.as_str(), reply.dst_ip.as_str()), ("10.0.0.10", "192.168.1.10"));
    assert_eq!(reply.ttl, START_TTL, "the reply is a fresh packet");
}

#[test]
fn failed_reply_ends_in_a_drop() {
    let net = example();
    let w = walkthrough(&net, "PC1", "10.0.0.11");
    assert!(!w.result.ok);
    let last = w.steps.last().unwrap();
    assert_eq!((last.phase, last.action, last.at.as_str()), (Phase::Reply, Action::Drop, "PC4"));
    assert!(last.summary.contains("no default gateway"), "{}", last.summary);
    assert!(w.steps.iter().any(|h| h.phase == Phase::Request && h.action == Action::Deliver));
}

#[test]
fn failure_at_source_is_one_drop() {
    let mut net = example();
    net.devices.iter_mut().find(|d| d.id == "PC4").unwrap().gw.clear();
    let w = walkthrough(&net, "PC4", "192.168.1.10");
    assert_eq!(w.steps.len(), 1);
    assert_eq!(w.steps[0].action, Action::Drop);
    assert!(w.steps[0].to.is_none());
}

#[test]
fn static_route_is_explained() {
    let mut b = B::new();
    b.dev("PC1", Kind::Pc, &[("eth0", "192.168.1.10", 24)], "192.168.1.1")
        .dev("R1", Kind::Router, &[("g0", "192.168.1.1", 24), ("g1", "172.16.0.1", 30)], "")
        .dev("R2", Kind::Router, &[("g0", "172.16.0.2", 30), ("g1", "10.0.2.1", 24)], "")
        .dev("PC2", Kind::Pc, &[("eth0", "10.0.2.10", 24)], "10.0.2.1")
        .link("PC1", "R1")
        .link("R1", "R2")
        .link("R2", "PC2")
        .route("R1", "10.0.2.0", 24, "172.16.0.2")
        .route("R2", "0.0.0.0", 0, "172.16.0.1");
    let w = walkthrough(&b.net, "PC1", "10.0.2.10");
    assert!(w.result.ok);
    let r1 = w.steps.iter().find(|h| h.phase == Phase::Request && h.at == "R1").unwrap();
    assert!(r1.summary.contains("static route 10.0.2.0/24 via 172.16.0.2"), "{}", r1.summary);
    let r2 = w.steps.iter().find(|h| h.phase == Phase::Request && h.at == "R2").unwrap();
    assert_eq!(r2.ttl, START_TTL - 2);
    let back = w.steps.iter().find(|h| h.phase == Phase::Reply && h.at == "R2").unwrap();
    assert!(back.summary.contains("default route via 172.16.0.1"), "{}", back.summary);
}

#[test]
fn invalid_address_has_no_hops() {
    let w = walkthrough(&example(), "PC1", "10.0.0");
    assert!(!w.result.ok);
    assert!(w.steps.is_empty());
}

#[test]
fn serializes_camel_case() {
    let w = walkthrough(&example(), "PC1", "10.0.0.10");
    let j = serde_json::to_value(&w).unwrap();
    let h = &j["steps"][2];
    assert_eq!(h["phase"], "request");
    assert_eq!(h["action"], "route");
    assert_eq!(h["inPort"], "g0");
    assert_eq!(h["srcIp"], "192.168.1.10");
    assert!(j["result"]["routersCrossed"].is_number());
}

#[test]
fn router_on_a_stick_shows_vlans_and_sub_interfaces() {
    let n = super::services_tests::campus();
    let w = walkthrough(&n, "A", "192.168.20.11");
    assert!(w.result.ok, "{}", w.result.message);
    let req: Vec<_> = w.steps.iter().filter(|s| s.phase == Phase::Request).collect();
    assert_eq!(req.iter().map(|s| s.at.as_str()).collect::<Vec<_>>(), ["A", "SW", "R1", "SW", "B"]);
    // Up the trunk in VLAN 10...
    assert_eq!(req[1].vlan, Some(10));
    assert!(req[1].summary.contains("VLAN 10 from port 1 out port 8 (trunk, tagged 10)"), "{}", req[1].summary);
    // ...routed onto the VLAN 20 sub-interface...
    assert_eq!(req[2].out_port.as_deref(), Some("g0.20"));
    assert!(req[2].summary.contains("out gi0/0.20"), "{}", req[2].summary);
    // ...and back down to B's access port in VLAN 20.
    assert_eq!(req[3].vlan, Some(20));
    assert!(req[3].summary.contains("from port 8 (trunk, tagged 20) out port 2"), "{}", req[3].summary);
}

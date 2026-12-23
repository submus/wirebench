use super::lab::{Goal, check_goals};
use super::*;

const SAMPLE: &str = include_str!("../../../public/labs/branch-office-troubleshoot.wblab");

fn sample() -> (Network, Vec<Goal>) {
    let v: serde_json::Value = serde_json::from_str(SAMPLE).unwrap();
    let net: Network = serde_json::from_value(v["network"].clone()).unwrap();
    let goals: Vec<Goal> = serde_json::from_value(v["goals"].clone()).unwrap();
    (net, goals)
}
fn dev_mut<'a>(net: &'a mut Network, name: &str) -> &'a mut Device {
    net.devices.iter_mut().find(|d| d.name == name).unwrap()
}
fn passed(net: &Network, goals: &[Goal]) -> Vec<String> {
    check_goals(net, goals).into_iter().filter(|r| r.ok).map(|r| r.id).collect()
}

#[test]
fn sample_lab_starts_broken() {
    let (net, goals) = sample();
    assert_eq!(goals.len(), 4);
    assert!(passed(&net, &goals).is_empty(), "no goal should pass before any fix");
    let r = check_goals(&net, &goals);
    assert!(r.iter().all(|g| g.detail.is_some()));
}

#[test]
fn sample_lab_is_solvable_and_needs_every_fix() {
    let fixes: [fn(&mut Network); 4] = [
        |n| dev_mut(n, "PC-A").gw = "192.168.1.1".into(),
        |n| n.links.push(Link { id: "fix".into(), a: End { dev: "pcb".into(), port: "eth0".into() }, b: End { dev: "s1".into(), port: "p2".into() } }),
        |n| dev_mut(n, "R1").ifaces.get_mut("g1").unwrap().ip = "10.1.1.1".into(),
        |n| dev_mut(n, "R1").routes.push(Route { net: "0.0.0.0".into(), prefix: 0, via: "10.1.1.2".into() }),
    ];
    let (net, goals) = sample();
    let mut all = net.clone();
    fixes.iter().for_each(|f| f(&mut all));
    assert_eq!(passed(&all, &goals).len(), 4, "{:?}", check_goals(&all, &goals));
    // Leaving out any single fix must leave at least one goal failing.
    for skip in 0..fixes.len() {
        let mut n = net.clone();
        fixes.iter().enumerate().filter(|(i, _)| *i != skip).for_each(|(_, f)| f(&mut n));
        assert!(passed(&n, &goals).len() < 4, "fix {skip} is not needed");
    }
}

#[test]
fn other_checks() {
    let (net, _) = sample();
    let goals: Vec<Goal> = serde_json::from_str(
        r#"[
        {"id":"c1","text":"","type":"cable","a":"pc-a","b":"S1"},
        {"id":"c2","text":"","type":"cable","a":"PC-B","b":"S1"},
        {"id":"a1","text":"","type":"address","device":"PC-A","ip":"192.168.1.10","prefix":24},
        {"id":"a2","text":"","type":"address","device":"R1","port":"g1","ip":"10.1.1.1"},
        {"id":"g1","text":"","type":"gateway","device":"PC-B","ip":"192.168.1.1"},
        {"id":"p1","text":"","type":"ping","from":"PC-B","to":"209.165.200.226","expect":false},
        {"id":"x","text":"","type":"ping","from":"Nobody","to":"1.1.1.1"}
    ]"#,
    )
    .unwrap();
    assert_eq!(passed(&net, &goals), vec!["c1", "a1", "g1", "p1"]);
}

const VLAN_LAB: &str = include_str!("../../../public/labs/office-vlans-dhcp-dns.wblab");

fn vlan_lab() -> (Network, Vec<Goal>) {
    let v: serde_json::Value = serde_json::from_str(VLAN_LAB).unwrap();
    (serde_json::from_value(v["network"].clone()).unwrap(), serde_json::from_value(v["goals"].clone()).unwrap())
}

/// Do what the instructions say. `helper20` leaves out the guest relay when false.
fn solve_vlan_lab(net: &mut Network, helper20: bool) {
    let sw = dev_mut(net, "SW-1");
    sw.ifaces.get_mut("p1").unwrap().vlan = 10;
    sw.ifaces.get_mut("p2").unwrap().vlan = 10;
    sw.ifaces.get_mut("p3").unwrap().vlan = 20;
    sw.ifaces.get_mut("p8").unwrap().mode = PortMode::Trunk;
    let r1 = dev_mut(net, "R1");
    r1.ifaces.insert("g0.10".into(), Iface { vlan: 10, helper: "10.0.0.10".into(), ..Iface::with_ip("192.168.10.1", 24) });
    let h = if helper20 { "10.0.0.10" } else { "" };
    r1.ifaces.insert("g0.20".into(), Iface { vlan: 20, helper: h.into(), ..Iface::with_ip("192.168.20.1", 24) });
    for pc in ["Staff-1", "Staff-2", "Guest-1"] {
        let id = net.devices.iter().find(|d| d.name == pc).unwrap().id.clone();
        if let Some(l) = run_command(net, &id, "ipconfig /renew", &Default::default()).lease {
            let d = dev_mut(net, pc);
            d.ifaces.get_mut("eth0").unwrap().ip = l.ip;
            d.gw = l.gateway;
            d.dns = l.dns;
        }
    }
}

#[test]
fn vlan_lab_starts_unsolved_and_is_solvable() {
    let (net, goals) = vlan_lab();
    assert!(passed(&net, &goals).is_empty(), "{:?}", check_goals(&net, &goals));
    let mut done = net.clone();
    solve_vlan_lab(&mut done, true);
    assert_eq!(passed(&done, &goals).len(), goals.len(), "{:?}", check_goals(&done, &goals));
    let mut partial = net.clone();
    solve_vlan_lab(&mut partial, false);
    assert_eq!(passed(&partial, &goals), ["st1", "st2", "ping"]);
    // Guest left in VLAN 10 gets a staff address: the goal notices.
    let mut wrong = net;
    solve_vlan_lab(&mut wrong, true);
    dev_mut(&mut wrong, "SW-1").ifaces.get_mut("p3").unwrap().vlan = 10;
    let id = wrong.devices.iter().find(|d| d.name == "Guest-1").unwrap().id.clone();
    let l = run_command(&wrong, &id, "ipconfig /renew", &Default::default()).lease.unwrap();
    dev_mut(&mut wrong, "Guest-1").ifaces.get_mut("eth0").unwrap().ip = l.ip;
    assert!(!passed(&wrong, &goals).contains(&"gu1".to_string()));
}

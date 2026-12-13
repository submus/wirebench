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

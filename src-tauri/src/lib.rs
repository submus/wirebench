//! Desktop shell. The UI calls these commands; the work happens in the `netsim` crate.

/// Run one ping (request and reply) through the simulation engine.
#[tauri::command]
fn ping(network: netsim::Network, src_id: String, dst_ip: String) -> netsim::PingResult {
    netsim::ping(&network, &src_id, &dst_ip)
}

/// Run one ping and return every hop, for the step-through animation.
#[tauri::command]
fn walkthrough(network: netsim::Network, src_id: String, dst_ip: String) -> netsim::hops::Walkthrough {
    netsim::walkthrough(&network, &src_id, &dst_ip)
}

/// Check lab goals against the learner's current network.
#[tauri::command]
fn check_goals(network: netsim::Network, goals: Vec<netsim::lab::Goal>) -> Vec<netsim::lab::GoalResult> {
    netsim::check_goals(&network, &goals)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ping, walkthrough, check_goals])
        .run(tauri::generate_context!())
        .expect("error while running Wirebench");
}

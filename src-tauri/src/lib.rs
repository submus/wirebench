//! Desktop shell. The UI calls these commands; the work happens in the `netsim` crate.

/// Run one ping (request and reply) through the simulation engine.
#[tauri::command]
fn ping(network: netsim::Network, src_id: String, dst_ip: String) -> netsim::PingResult {
    netsim::ping(&network, &src_id, &dst_ip)
}

/// Check lab goals against the learner's current network.
#[tauri::command]
fn check_goals(network: netsim::Network, goals: Vec<netsim::lab::Goal>) -> Vec<netsim::lab::GoalResult> {
    netsim::check_goals(&network, &goals)
}

/// Run one command in a device's terminal.
#[tauri::command]
fn run_command(network: netsim::Network, dev_id: String, line: String) -> netsim::cli::Output {
    netsim::run_command(&network, &dev_id, &line)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ping, check_goals, run_command])
        .run(tauri::generate_context!())
        .expect("error while running Wirebench");
}

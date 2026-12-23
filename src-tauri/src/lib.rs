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

/// Run one command in a device's terminal.
#[tauri::command]
fn run_command(network: netsim::Network, dev_id: String, line: String, session: netsim::cli::Session) -> netsim::cli::Output {
    netsim::run_command(&network, &dev_id, &line, &session)
}

/// The ARP and MAC tables after a ping.
#[tauri::command]
fn learn(network: netsim::Network, tables: netsim::tables::Tables, src_id: String, dst_ip: String) -> netsim::tables::Tables {
    netsim::learn(&network, &tables, &src_id, &dst_ip)
}

/// Read a topology file the user picked in the open dialog.
#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("Could not read {path}: {e}"))
}

/// Write a topology file to the path the user picked in the save dialog.
#[tauri::command]
fn write_text_file(path: String, contents: String) -> Result<(), String> {
    std::fs::write(&path, contents).map_err(|e| format!("Could not write {path}: {e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![ping, walkthrough, check_goals, run_command, learn, read_text_file, write_text_file])
        .run(tauri::generate_context!())
        .expect("error while running Wirebench");
}

//! Desktop shell. The UI calls these commands; the work happens in the `netsim` crate.

/// Run one ping (request and reply) through the simulation engine.
#[tauri::command]
fn ping(network: netsim::Network, src_id: String, dst_ip: String) -> netsim::PingResult {
    netsim::ping(&network, &src_id, &dst_ip)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ping])
        .run(tauri::generate_context!())
        .expect("error while running Wirebench");
}

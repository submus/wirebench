//! Browser build: the same Rust engine, compiled to WebAssembly.
use wasm_bindgen::prelude::*;

/// Takes the network as JSON, returns a PingResult as JSON.
#[wasm_bindgen]
pub fn ping(network_json: &str, src_id: &str, dst_ip: &str) -> Result<String, JsError> {
    let net: netsim::Network = serde_json::from_str(network_json)?;
    Ok(serde_json::to_string(&netsim::ping(&net, src_id, dst_ip))?)
}

/// Takes the network and a list of lab goals as JSON, returns the goal results as JSON.
#[wasm_bindgen]
pub fn check_goals(network_json: &str, goals_json: &str) -> Result<String, JsError> {
    let net: netsim::Network = serde_json::from_str(network_json)?;
    let goals: Vec<netsim::lab::Goal> = serde_json::from_str(goals_json)?;
    Ok(serde_json::to_string(&netsim::check_goals(&net, &goals))?)
}

/// Takes the network as JSON, returns a Walkthrough (ping result plus per-hop events) as JSON.
#[wasm_bindgen]
pub fn walkthrough(network_json: &str, src_id: &str, dst_ip: &str) -> Result<String, JsError> {
    let net: netsim::Network = serde_json::from_str(network_json)?;
    Ok(serde_json::to_string(&netsim::walkthrough(&net, src_id, dst_ip))?)
}

/// Runs one terminal command on a device, returns the output as JSON. The session is the
/// configuration mode and learned tables, as JSON.
#[wasm_bindgen]
pub fn run_command(network_json: &str, dev_id: &str, line: &str, session_json: &str) -> Result<String, JsError> {
    let net: netsim::Network = serde_json::from_str(network_json)?;
    let session: netsim::cli::Session = serde_json::from_str(session_json)?;
    Ok(serde_json::to_string(&netsim::run_command(&net, dev_id, line, &session))?)
}

/// Takes the network and the ARP and MAC tables as JSON, returns the tables after a ping as JSON.
#[wasm_bindgen]
pub fn learn(network_json: &str, tables_json: &str, src_id: &str, dst_ip: &str) -> Result<String, JsError> {
    let net: netsim::Network = serde_json::from_str(network_json)?;
    let tables: netsim::tables::Tables = serde_json::from_str(tables_json)?;
    Ok(serde_json::to_string(&netsim::learn(&net, &tables, src_id, dst_ip))?)
}

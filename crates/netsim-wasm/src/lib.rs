//! Browser build: the same Rust engine, compiled to WebAssembly.
use wasm_bindgen::prelude::*;

/// Takes the network as JSON, returns a PingResult as JSON.
#[wasm_bindgen]
pub fn ping(network_json: &str, src_id: &str, dst_ip: &str) -> Result<String, JsError> {
    let net: netsim::Network = serde_json::from_str(network_json)?;
    Ok(serde_json::to_string(&netsim::ping(&net, src_id, dst_ip))?)
}

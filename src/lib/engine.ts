// One API, two backends: the desktop app calls Rust through Tauri,
// the browser build calls the same Rust code compiled to WebAssembly.
import type { CliOutput, CliSession, Goal, GoalResult, Network, PingResult, Tables, Walkthrough } from './types';

export const isDesktop = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
export const engineName = isDesktop ? 'Rust engine (native)' : 'Rust engine (WebAssembly)';

let wasm: Promise<typeof import('../wasm/netsim_wasm.js')> | null = null;
function loadWasm() {
  wasm ??= import('../wasm/netsim_wasm.js').then(async (m) => { await m.default(); return m; });
  return wasm;
}

export async function ping(network: Network, srcId: string, dstIp: string): Promise<PingResult> {
  const net = { devices: network.devices, links: network.links };
  if (isDesktop) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<PingResult>('ping', { network: net, srcId, dstIp });
  }
  const m = await loadWasm();
  return JSON.parse(m.ping(JSON.stringify(net), srcId, dstIp));
}

/** A ping plus one event per hop, for the step-through animation. */
export async function walkthrough(network: Network, srcId: string, dstIp: string): Promise<Walkthrough> {
  const net = { devices: network.devices, links: network.links };
  if (isDesktop) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<Walkthrough>('walkthrough', { network: net, srcId, dstIp });
  }
  const m = await loadWasm();
  return JSON.parse(m.walkthrough(JSON.stringify(net), srcId, dstIp));
}

/** Check lab goals against the current network. */
export async function checkGoals(network: Network, goals: Goal[]): Promise<GoalResult[]> {
  const net = { devices: network.devices, links: network.links };
  if (isDesktop) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<GoalResult[]>('check_goals', { network: net, goals });
  }
  const m = await loadWasm();
  return JSON.parse(m.check_goals(JSON.stringify(net), JSON.stringify(goals)));
}

/** Run one command in a device's terminal. */
export async function runCommand(network: Network, devId: string, line: string, session: CliSession): Promise<CliOutput> {
  const net = { devices: network.devices, links: network.links };
  if (isDesktop) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<CliOutput>('run_command', { network: net, devId, line, session });
  }
  const m = await loadWasm();
  return JSON.parse(m.run_command(JSON.stringify(net), devId, line, JSON.stringify(session)));
}

/** The ARP and MAC tables after a ping from `srcId` to `dstIp`. */
export async function learn(network: Network, tables: Tables, srcId: string, dstIp: string): Promise<Tables> {
  const net = { devices: network.devices, links: network.links };
  if (isDesktop) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<Tables>('learn', { network: net, tables, srcId, dstIp });
  }
  const m = await loadWasm();
  return JSON.parse(m.learn(JSON.stringify(net), JSON.stringify(tables), srcId, dstIp));
}

/** Load the engine early so the first ping is instant. */
export function warmUp() { if (!isDesktop) loadWasm().catch(() => {}); }

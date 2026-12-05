// Mirrors the Rust types in crates/netsim/src/lib.rs. x/y and seq are UI-only.
export type Kind = 'pc' | 'switch' | 'router';
export interface Iface { ip: string; prefix: number }
export interface Route { net: string; prefix: number; via: string }
export interface Device {
  id: string; type: Kind; name: string; x: number; y: number;
  ifaces: Record<string, Iface>; gw: string; routes: Route[];
}
export interface End { dev: string; port: string }
export interface Link { id: string; a: End; b: End }
export interface Network { devices: Device[]; links: Link[]; seq: Record<string, number> }

export interface Trace { ok: boolean; path: string[]; reason?: string; at?: string }
export interface PingResult { ok: boolean; request: Trace; reply?: Trace; message: string; routersCrossed: number }

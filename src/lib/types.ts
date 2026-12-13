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

// Lab files (.wblab). Goal checks mirror crates/netsim/src/lab.rs. See docs/labs.md.
export type GoalCheck =
  | { type: 'ping'; from: string; to: string; expect?: boolean }
  | { type: 'cable'; a: string; b: string }
  | { type: 'address'; device: string; port?: string; ip: string; prefix?: number }
  | { type: 'gateway'; device: string; ip: string };
export type Goal = { id: string; text: string } & GoalCheck;
export interface GoalResult { id: string; ok: boolean; detail?: string }
export interface Question { id: string; text: string }
export interface Lab {
  format: 'wirebench-lab'; version: 1;
  id: string; title: string; summary?: string; level?: string; minutes?: number;
  /** Markdown shown in the Guide tab. */
  instructions: string;
  /** Optional worksheet: a data: URL (self-contained file) or a path bundled with the app. */
  pdf?: string;
  goals: Goal[];
  questions?: Question[];
  network: Network;
}

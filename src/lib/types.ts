// Mirrors the Rust types in crates/netsim/src/lib.rs. x/y and seq are UI-only.
export type Kind = 'pc' | 'server' | 'switch' | 'router';
/** Router keys like `g0.10` are sub-interfaces: they use 802.1Q tag `vlan` on port `g0`. */
export interface Iface {
  ip: string; prefix: number;
  /** Switch ports. */
  mode?: 'access' | 'trunk';
  /** Switch access VLAN, or a router sub-interface's tag. Default 1. */
  vlan?: number;
  /** Trunk: untagged VLAN (default 1) and allowed VLANs (empty = all). */
  native?: number; allowed?: number[];
  shutdown?: boolean;
  /** Router: DHCP relay target. */
  helper?: string;
}
export interface Route { net: string; prefix: number; via: string }
export interface Pool { name: string; net: string; prefix: number; start: string; end: string; gateway: string; dns: string }
export interface DnsRecord { name: string; ip: string }
export interface Device {
  id: string; type: Kind; name: string; x: number; y: number;
  ifaces: Record<string, Iface>; gw: string; routes: Route[];
  /** Hosts: address from DHCP, and the DNS server to ask. */
  dhcp: boolean; dns: string;
  /** DHCP pools served (routers, servers) and DNS records answered (servers). */
  pools: Pool[]; records: DnsRecord[];
}
export interface End { dev: string; port: string }
export interface Link { id: string; a: End; b: End }
export interface Network { devices: Device[]; links: Link[]; seq: Record<string, number> }

export interface Trace { ok: boolean; path: string[]; reason?: string; at?: string }
export interface Lease { ip: string; prefix: number; gateway: string; dns: string; server: string; pool: string; relay?: string }
/** Terminal output. Mirrors crates/netsim/src/cli.rs. */
export interface CliLine { text: string; cls: 'out' | 'ok' | 'bad' | 'hint' | 'head' }
export interface CliAnim { path: string[]; kind: 'request' | 'reply' | 'fail' | 'dhcp' | 'dns' }
export interface CliOutput {
  lines: CliLine[]; anims: CliAnim[]; lease?: Lease; release: boolean; clear: boolean; walkthrough?: Walkthrough;
  /** Set when the command changed them: the prompt's mode, the device's configuration, the learned tables. */
  mode?: string; device?: Omit<Device, 'x' | 'y'>; tables?: Tables;
}
/** What switches, routers and hosts have learned from traffic, by device id. Mirrors crates/netsim/src/tables.rs. */
export interface Tables {
  arp: Record<string, { ip: string; mac: string; iface: string }[]>;
  mac: Record<string, { mac: string; vlan: number; port: string }[]>;
}
/** `mode` is empty, or where the terminal is in configuration: `config`, `if:<ports>` or `pool:<name>`. */
export interface CliSession { mode: string; tables: Tables }
export interface PingResult { ok: boolean; request: Trace; reply?: Trace; message: string; routersCrossed: number }

// Step-through animation. Mirrors crates/netsim/src/hops.rs.
export type Phase = 'request' | 'reply';
export type HopAction = 'send' | 'forward' | 'route' | 'deliver' | 'drop';
export interface Step {
  phase: Phase; action: HopAction;
  /** Device doing the work in this step. */
  at: string;
  /** Set when the packet travels on to another device in this step. */
  to?: string; link?: string; inPort?: string; outPort?: string;
  srcIp: string; dstIp: string; ttl: number; layer: 2 | 3; vlan?: number; summary: string;
}
export interface Walkthrough { result: PingResult; steps: Step[] }

// Lab files (.wblab). Goal checks mirror crates/netsim/src/lab.rs. See docs/labs.md.
export type GoalCheck =
  | { type: 'ping'; from: string; to: string; expect?: boolean }
  | { type: 'cable'; a: string; b: string }
  | { type: 'address'; device: string; port?: string; ip: string; prefix?: number }
  | { type: 'gateway'; device: string; ip: string }
  | { type: 'dhcp'; device: string; subnet?: string }
  | { type: 'resolve'; from: string; name: string; ip?: string };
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

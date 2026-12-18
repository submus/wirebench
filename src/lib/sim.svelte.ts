// Step-through mode: play, pause and step a ping one hop at a time.
// The engine returns every hop up front (see crates/netsim/src/hops.rs); this file only
// decides which hop is on screen and how far the packet has travelled along its cable.
import type { Hop, Network, PingResult } from './types';
import { app, dev, log, toast } from './store.svelte';
import { validIp } from './ip';
import { walkthrough } from './engine';

export const SPEEDS = [0.5, 1, 2] as const;

export const sim = $state({
  open: false,
  hops: [] as Hop[],
  result: null as PingResult | null,
  /** Index of the hop on screen. */
  cursor: 0,
  /** How far the packet is along the current hop's cable: 0 at `at`, 1 at `to`. */
  t: 0,
  playing: false,
  speed: 1 as (typeof SPEEDS)[number],
  /** The network was edited after this run, so the hops may be out of date. */
  stale: false,
  src: '',
  dst: '',
  /** Bottom panel tab. */
  tab: 'log' as 'log' | 'hops',
});

export const current = () => sim.hops[sim.cursor] as Hop | undefined;
export const atEnd = () => sim.cursor >= sim.hops.length - 1;

/** What the engine cares about: everything but positions. */
export const netKey = (n: Network) =>
  JSON.stringify([n.devices.map(({ x: _x, y: _y, ...d }) => d), n.links]);
let key = '';
export function checkStale() { if (sim.open && !sim.stale && netKey(app.net) !== key) sim.stale = true; }

/* ---------- timing ---------- */
// Every async loop holds the generation it started with and stops when it changes.
let gen = 0;
/** Generation of the hop animation in progress, if any. */
let movingGen = -1;
const DWELL = 750;

function wait(ms: number, g: number) {
  return new Promise<boolean>((res) => setTimeout(() => res(g === gen), ms));
}

function hopDuration(h: Hop) {
  const a = dev(h.at), b = h.to ? dev(h.to) : undefined;
  if (!a || !b) return 0;
  return Math.max(420, Math.hypot(b.x - a.x, b.y - a.y) * 1.9) / sim.speed;
}

/** Move the packet along the current hop's cable, from wherever it is now. */
function travel(g: number) {
  return new Promise<boolean>((res) => {
    const h = current();
    const dur = h ? hopDuration(h) : 0;
    if (!dur) return res(true);
    const t0 = performance.now() - sim.t * dur;
    movingGen = g;
    const tick = (now: number) => {
      if (g !== gen) return res(false);
      sim.t = Math.min(1, (now - t0) / dur);
      if (sim.t < 1) requestAnimationFrame(tick); else { if (movingGen === g) movingGen = -1; res(true); }
    };
    requestAnimationFrame(tick);
  });
}

function arrive() {
  sim.cursor++; sim.t = 0;
  if (atEnd()) finish();
}

let logged = false;
function finish() {
  const r = sim.result;
  if (r && !logged) logged = true, log(`  ${r.ok ? '✓' : '✕'} ${r.message}`, r.ok ? 'ok' : 'bad');
}

/** Run one hop. Returns false if interrupted or already at the end. */
async function stepOnce(g: number) {
  if (atEnd()) return false;
  if (!(await travel(g))) return false;
  arrive();
  return true;
}

/* ---------- controls ---------- */
export async function start(srcId = app.ping.from, dstIp = app.ping.to.trim()) {
  const src = dev(srcId);
  if (!src) return toast('Add a PC or router first');
  if (!validIp(dstIp)) return toast('Enter a valid destination IP');
  gen++;
  try {
    const net = $state.snapshot(app.net) as Network;
    const w = await walkthrough(net, src.id, dstIp);
    if (!w.hops.length) { log(`  ✕ ${w.result.message}`, 'bad'); return toast(w.result.message); }
    key = netKey(net); logged = false;
    Object.assign(sim, { open: true, hops: w.hops, result: w.result, cursor: 0, t: 0, playing: false, stale: false, src: src.id, dst: dstIp, tab: 'hops' });
    log(`${src.name} › step through ping ${dstIp} (${w.hops.length} steps)`);
    if (sim.hops.length === 1) finish();
  } catch (e) {
    log(`  ✕ Engine error: ${e}`, 'bad');
  }
}

/** Run the same ping again on the current network. */
export function replay() { return start(sim.src, sim.dst); }

export async function next() {
  if (sim.playing) pause();
  // A second press while the packet is moving skips to the end of the hop.
  if (movingGen === gen) { gen++; if (!atEnd()) arrive(); return; }
  await stepOnce(++gen);
}

export function back() {
  pause();
  if (sim.t > 0) sim.t = 0;
  else if (sim.cursor > 0) sim.cursor--;
}

export function jump(i: number) {
  pause();
  sim.cursor = Math.max(0, Math.min(sim.hops.length - 1, i)); sim.t = 0;
}

export async function play() {
  if (!sim.open) return;
  if (atEnd()) { sim.cursor = 0; sim.t = 0; }
  const g = ++gen;
  sim.playing = true;
  // Resume mid-cable without the pause at the device.
  if (sim.t > 0 && !(await stepOnce(g))) { if (g === gen) sim.playing = false; return; }
  while (g === gen && !atEnd()) {
    if (!(await wait(DWELL / sim.speed, g))) return;
    if (!(await stepOnce(g))) break;
  }
  if (g === gen) sim.playing = false;
}

export function pause() { gen++; sim.playing = false; }
export function toggle() { if (sim.playing) pause(); else play(); }

export function close() {
  pause();
  Object.assign(sim, { open: false, hops: [], result: null, cursor: 0, t: 0, stale: false, tab: 'log' });
}

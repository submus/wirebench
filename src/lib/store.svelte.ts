import type { Device, Kind, Link, Network, Tables } from './types';
import { TYPES, isHost } from './devices';
import { validIp } from './ip';
import { learn, ping as enginePing } from './engine';
import { normalizeNet } from './normalize';

export type Selection = { kind: 'dev' | 'link'; id: string } | null;
export type LogLine = { t: string; msg: string; cls: 'ok' | 'bad' | 'info' | 'warn' };
export type Packet = { id: number; x: number; y: number; color: string };

const STORAGE = 'wirebench';
const DOC_KEY = 'wirebench-doc';
const uid = () => Math.random().toString(36).slice(2, 9);
const emptyNet = (): Network => ({ devices: [], links: [], seq: {} });

function loadNet(): Network {
  try {
    const s = JSON.parse(localStorage.getItem(STORAGE) || 'null');
    if (s?.devices && s?.links) return normalizeNet({ seq: {}, ...s });
  } catch { /* ignore */ }
  return emptyNet();
}

export const app = $state({
  net: loadNet(),
  sel: null as Selection,
  /** Device ids when two or more devices are selected (then `sel` is null). */
  multi: [] as string[],
  mode: 'select' as 'select' | 'connect',
  pick: null as string | null,
  view: { x: 0, y: 0, z: 1 },
  logs: [] as LogLine[],
  packets: [] as Packet[],
  flash: {} as Record<string, 'flash' | 'flashbad'>,
  toast: '',
  busy: false,
  theme: (localStorage.getItem('wirebench-theme') as 'dark' | 'light') || 'dark',
  ping: { from: '', to: '' },
  minimap: localStorage.getItem('wirebench-minimap') !== 'off',
});

/** The open topology file: its name, and whether it has changes that are not saved yet. */
export const doc = $state(loadDoc());
/** How many steps undo and redo can take, for the toolbar buttons. */
export const hist = $state({ undo: 0, redo: 0 });

/** What devices learned from traffic. Kept only while the app is open, like a real device's memory. */
export const learned = $state({ tables: { arp: {}, mac: {} } as Tables });
export async function learnFromPing(net: Network, srcId: string, dstIp: string) {
  learned.tables = await learn(net, $state.snapshot(learned.tables) as Tables, srcId, dstIp);
}

/* ---------- lookups ---------- */
export const dev = (id: string) => app.net.devices.find((d) => d.id === id);
export const linksOf = (id: string) => app.net.links.filter((l) => l.a.dev === id || l.b.dev === id);
export const linkAt = (id: string, port: string) =>
  app.net.links.find((l) => (l.a.dev === id && l.a.port === port) || (l.b.dev === id && l.b.port === port));
export const otherEnd = (l: Link, id: string, port: string) => (l.a.dev === id && l.a.port === port ? l.b : l.a);
const freePort = (d: Device) => TYPES[d.type].ports.find((p) => !linkAt(d.id, p));

export function ipLabel(d: Device) {
  if (d.type === 'switch') return `${linksOf(d.id).length}/8 ports`;
  if (isHost(d.type)) return validIp(d.ifaces.eth0.ip) ? `${d.ifaces.eth0.ip.trim()}/${d.ifaces.eth0.prefix}` : d.dhcp ? 'DHCP: no lease' : 'no IP';
  const n = Object.values(d.ifaces).filter((f) => validIp(f.ip)).length;
  return n ? `${n} interface${n > 1 ? 's' : ''} up` : 'not configured';
}

/* ---------- persistence and undo history ---------- */
// Every edit ends with save(). It is debounced, so a burst of typing or nudging
// becomes one undo step. Each step is a JSON snapshot of the network.
const MAX_HISTORY = 200;
let past: string[] = [], future: string[] = [];
let present = JSON.stringify($state.snapshot(app.net));
let savedJson: string | null = null;

function loadDoc(): { name: string; path: string | null; dirty: boolean } {
  try {
    const d = JSON.parse(localStorage.getItem(DOC_KEY) || 'null');
    if (typeof d?.name === 'string') return { name: d.name, path: d.path ?? null, dirty: !!d.dirty };
  } catch { /* ignore */ }
  return { name: 'Untitled', path: null, dirty: false };
}
function persist() {
  try {
    localStorage.setItem(STORAGE, present);
    localStorage.setItem(DOC_KEY, JSON.stringify(doc));
  } catch { /* ignore */ }
}
const syncHist = () => { hist.undo = past.length; hist.redo = future.length; };

function record() {
  const j = JSON.stringify($state.snapshot(app.net));
  if (j === present) return;
  past.push(present); if (past.length > MAX_HISTORY) past.shift();
  future = []; present = j;
  doc.dirty = j !== savedJson;
  syncHist(); persist();
}
let saveT: ReturnType<typeof setTimeout>;
export function save() { clearTimeout(saveT); saveT = setTimeout(record, 150); }
/** Record any pending edit right away (before undo, save to disk, etc). */
export function flush() { clearTimeout(saveT); record(); }

function restore(json: string) {
  present = json; app.net = JSON.parse(json);
  const ids = new Set(app.net.devices.map((d) => d.id));
  app.multi = app.multi.filter((id) => ids.has(id));
  if (app.multi.length < 2) app.multi = [];
  if (app.sel && !(app.sel.kind === 'dev' ? ids.has(app.sel.id) : app.net.links.some((l) => l.id === app.sel!.id))) app.sel = null;
  app.pick = null;
  doc.dirty = json !== savedJson;
  syncHist(); persist();
}
export function undo() {
  flush(); if (!past.length) return toast('Nothing to undo');
  future.push(present); restore(past.pop()!);
}
export function redo() {
  flush(); if (!future.length) return toast('Nothing to redo');
  past.push(present); restore(future.pop()!);
}
/** Start a fresh document: forget history and file info. */
function resetDoc(name = 'Untitled', path: string | null = null) {
  clearTimeout(saveT);
  past = []; future = []; present = JSON.stringify($state.snapshot(app.net));
  savedJson = path ? present : null;
  doc.name = name; doc.path = path; doc.dirty = false;
  syncHist(); persist();
}
/** The current network as saved to disk, and a hook to mark it saved. */
export function currentJson() { flush(); return present; }
export function markSaved(name: string, path: string | null) {
  savedJson = present; doc.name = name; doc.path = path; doc.dirty = false; persist();
}

export function log(msg: string, cls: LogLine['cls'] = 'info') {
  app.logs.push({ t: new Date().toTimeString().slice(0, 8), msg, cls });
}
let toastT: ReturnType<typeof setTimeout>;
export function toast(m: string) {
  app.toast = m; clearTimeout(toastT); toastT = setTimeout(() => (app.toast = ''), 2200);
}
export function setMinimap(on: boolean) {
  app.minimap = on;
  try { localStorage.setItem('wirebench-minimap', on ? 'on' : 'off'); } catch { /* ignore */ }
}
export function setTheme(t: 'dark' | 'light') {
  app.theme = t; document.documentElement.dataset.theme = t;
  try { localStorage.setItem('wirebench-theme', t); } catch { /* ignore */ }
}

/* ---------- editing ---------- */
function makeDevice(type: Kind, x: number, y: number): Device {
  app.net.seq[type] = (app.net.seq[type] || 0) + 1;
  const ifaces: Device['ifaces'] = {};
  TYPES[type].ports.forEach((p) => (ifaces[p] = { ip: '', prefix: 24 }));
  return { id: uid(), type, name: `${TYPES[type].prefix}-${app.net.seq[type]}`, x: Math.round(x), y: Math.round(y), ifaces, gw: '', routes: [], dhcp: false, dns: '', pools: [], records: [] };
}
export function addDevice(type: Kind, x: number, y: number) {
  const d = makeDevice(type, x, y);
  app.net.devices.push(d);
  selectDevices([d.id]);
  log(`Added ${d.name}`); save();
}
export function connect(aId: string, bId: string) {
  if (aId === bId) return;
  const a = dev(aId)!, b = dev(bId)!;
  const pa = freePort(a), pb = freePort(b);
  if (!pa) return toast(`${a.name} has no free port`);
  if (!pb) return toast(`${b.name} has no free port`);
  app.net.links.push({ id: uid(), a: { dev: aId, port: pa }, b: { dev: bId, port: pb } });
  log(`Cable: ${a.name} ${TYPES[a.type].portLabel(pa)} ↔ ${b.name} ${TYPES[b.type].portLabel(pb)}`); save();
}
export function removeSelected() {
  if (app.multi.length) {
    const ids = new Set(app.multi);
    app.net.links = app.net.links.filter((l) => !ids.has(l.a.dev) && !ids.has(l.b.dev));
    app.net.devices = app.net.devices.filter((x) => !ids.has(x.id));
    log(`Removed ${ids.size} devices`);
    selectNone(); save(); return;
  }
  const s = app.sel; if (!s) return;
  if (s.kind === 'dev') {
    const d = dev(s.id);
    app.net.links = app.net.links.filter((l) => l.a.dev !== s.id && l.b.dev !== s.id);
    app.net.devices = app.net.devices.filter((x) => x.id !== s.id);
    log(`Removed ${d?.name}`);
  } else {
    app.net.links = app.net.links.filter((l) => l.id !== s.id);
    log('Removed cable');
  }
  app.sel = null; save();
}
export function setMode(m: 'select' | 'connect') { app.mode = m; app.pick = null; }
export function clearAll() {
  if (!app.net.devices.length) return;
  app.net = emptyNet(); selectNone(); save(); log('Canvas cleared (undo brings it back)');
}
/** Load a whole new network as a new document (no undo back past this point). */
export function replaceNet(n: Network, name?: string, path: string | null = null) {
  app.net = normalizeNet({ ...n, seq: n.seq ?? {} }); selectNone(); app.pick = null;
  learned.tables = { arp: {}, mac: {} };
  resetDoc(name, path);
}

export function loadExample() {
  app.net = emptyNet();
  const mk = (type: Kind, x: number, y: number, ips: Record<string, string> = {}, gw = '') => {
    const d = makeDevice(type, x, y);
    Object.entries(ips).forEach(([p, ip]) => (d.ifaces[p].ip = ip));
    d.gw = gw; app.net.devices.push(d); return d;
  };
  const link = (a: Device, b: Device) => app.net.links.push({ id: uid(), a: { dev: a.id, port: freePort(a)! }, b: { dev: b.id, port: freePort(b)! } });
  const pc1 = mk('pc', -540, -160, { eth0: '192.168.1.10' }, '192.168.1.1');
  const pc2 = mk('pc', -540, 160, { eth0: '192.168.1.11' }, '192.168.1.1');
  const s1 = mk('switch', -270, 0);
  const r1 = mk('router', 0, 0, { g0: '192.168.1.1', g1: '10.0.0.1' });
  const s2 = mk('switch', 270, 0);
  const pc3 = mk('pc', 540, -160, { eth0: '10.0.0.10' }, '10.0.0.1');
  const pc4 = mk('pc', 540, 160, { eth0: '10.0.0.11' }); // gateway left out on purpose
  link(pc1, s1); link(pc2, s1); link(s1, r1); link(r1, s2); link(s2, pc3); link(s2, pc4);
  selectNone(); save();
  app.ping = { from: pc1.id, to: '10.0.0.10' };
  log('Loaded example: two networks joined by R-1. PC-4 has no gateway on purpose, so its replies fail. Try fixing it.', 'warn');
}

/* ---------- selection ---------- */
export const isSelected = (id: string) => app.multi.includes(id) || (app.sel?.kind === 'dev' && app.sel.id === id);
export function selectedIds(): string[] {
  if (app.multi.length) return [...app.multi];
  return app.sel?.kind === 'dev' ? [app.sel.id] : [];
}
export function selectDevices(ids: string[]) {
  ids = [...new Set(ids)];
  if (ids.length > 1) { app.multi = ids; app.sel = null; }
  else { app.multi = []; app.sel = ids.length ? { kind: 'dev', id: ids[0] } : null; }
}
export function selectLink(id: string) { app.multi = []; app.sel = { kind: 'link', id }; }
export function selectNone() { app.multi = []; app.sel = null; }
export function toggleSelected(id: string) {
  const cur = selectedIds();
  selectDevices(cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id]);
}
export function selectAll() { selectDevices(app.net.devices.map((d) => d.id)); }

/** Move the selected devices by a few pixels (arrow keys). */
export function nudge(dx: number, dy: number) {
  const ids = selectedIds(); if (!ids.length) return;
  for (const id of ids) { const d = dev(id); if (d) { d.x += dx; d.y += dy; } }
  save();
}
/** Line selected devices up on one row or column, or space them evenly. */
export function arrange(how: 'row' | 'column' | 'spread-x' | 'spread-y') {
  const ds = selectedIds().map(dev).filter((d): d is Device => !!d);
  if (ds.length < 2) return;
  const avg = (k: 'x' | 'y') => Math.round(ds.reduce((s, d) => s + d[k], 0) / ds.length / 4) * 4;
  if (how === 'row') { const y = avg('y'); ds.forEach((d) => (d.y = y)); }
  else if (how === 'column') { const x = avg('x'); ds.forEach((d) => (d.x = x)); }
  else {
    const k = how === 'spread-x' ? 'x' : 'y';
    ds.sort((a, b) => a[k] - b[k]);
    const a = ds[0][k], step = (ds[ds.length - 1][k] - a) / (ds.length - 1);
    ds.forEach((d, i) => (d[k] = Math.round((a + step * i) / 4) * 4));
  }
  save();
}

/* ---------- clipboard ---------- */
// Copies the selected devices and the cables between them. Pasted copies keep their
// settings (IP addresses included) and get fresh names.
let clip: { devices: Device[]; links: Link[] } | null = null;
let pasteCount = 0;
export const hasClip = () => !!clip;

export function copySelection(quiet = false) {
  const ids = new Set(selectedIds());
  if (!ids.size) { if (!quiet) toast('Select one or more devices to copy'); return false; }
  const net = $state.snapshot(app.net) as Network;
  clip = {
    devices: net.devices.filter((d) => ids.has(d.id)),
    links: net.links.filter((l) => ids.has(l.a.dev) && ids.has(l.b.dev)),
  };
  pasteCount = 0;
  if (!quiet) toast(`Copied ${ids.size} device${ids.size > 1 ? 's' : ''}`);
  return true;
}
export function cutSelection() { if (copySelection(true)) { const n = clip!.devices.length; removeSelected(); toast(`Cut ${n} device${n > 1 ? 's' : ''}`); } }

function freshName(type: Kind) {
  const names = new Set(app.net.devices.map((d) => d.name));
  let name;
  do { app.net.seq[type] = (app.net.seq[type] || 0) + 1; name = `${TYPES[type].prefix}-${app.net.seq[type]}`; } while (names.has(name));
  return name;
}
export function paste() {
  if (!clip) return toast('Nothing to paste yet');
  pasteCount++;
  const ox = 24 * pasteCount, oy = 80 * pasteCount, map = new Map<string, string>();
  for (const d of structuredClone(clip.devices)) {
    const id = uid(); map.set(d.id, id);
    app.net.devices.push({ ...d, id, name: freshName(d.type), x: d.x + ox, y: d.y + oy });
  }
  for (const l of clip.links) {
    app.net.links.push({ id: uid(), a: { dev: map.get(l.a.dev)!, port: l.a.port }, b: { dev: map.get(l.b.dev)!, port: l.b.port } });
  }
  selectDevices([...map.values()]);
  log(`Pasted ${map.size} device${map.size > 1 ? 's' : ''}`); save();
}
export function duplicate() { if (copySelection(true)) paste(); }

/* ---------- ping + animation ---------- */
let pktSeq = 0;
export function flash(id: string | undefined, cls: 'flash' | 'flashbad', ms: number) {
  if (!id) return;
  app.flash[id] = cls;
  setTimeout(() => { if (app.flash[id] === cls) delete app.flash[id]; }, ms);
}
export function animate(path: string[], color: string): Promise<void> {
  return new Promise((res) => {
    if (path.length < 2) return res();
    const id = ++pktSeq;
    const start = dev(path[0])!;
    app.packets.push({ id, x: start.x, y: start.y, color });
    const pkt = app.packets.find((p) => p.id === id)!;
    let i = 0;
    const step = () => {
      const a = dev(path[i]), b = dev(path[i + 1]);
      if (!a || !b) { app.packets = app.packets.filter((p) => p.id !== id); return res(); }
      const dur = Math.max(320, Math.hypot(b.x - a.x, b.y - a.y) * 1.6), t0 = performance.now();
      const tick = (now: number) => {
        const t = Math.min(1, (now - t0) / dur), e = t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
        pkt.x = a.x + (b.x - a.x) * e; pkt.y = a.y + (b.y - a.y) * e;
        if (t < 1) return void requestAnimationFrame(tick);
        i++; flash(path[i], 'flash', 220);
        if (i >= path.length - 1) { app.packets = app.packets.filter((p) => p.id !== id); res(); } else step();
      };
      requestAnimationFrame(tick);
    };
    step();
  });
}

export async function sendPing() {
  if (app.busy) return;
  const src = dev(app.ping.from), dstIp = app.ping.to.trim();
  if (!src) return toast('Add a PC or router first');
  if (!validIp(dstIp)) return toast('Enter a valid destination IP');
  app.busy = true;
  try {
    log(`${src.name} › ping ${dstIp}`);
    const net = $state.snapshot(app.net) as Network;
    const r = await enginePing(net, src.id, dstIp);
    await learnFromPing(net, src.id, dstIp);
    await animate(r.request.path, r.request.ok ? 'var(--pkt)' : 'var(--bad)');
    if (!r.request.ok) { flash(r.request.at, 'flashbad', 1100); log(`  ✕ ${r.message}`, 'bad'); return; }
    if (r.reply) await animate(r.reply.path, r.reply.ok ? 'var(--ok)' : 'var(--bad)');
    if (!r.ok) { flash(r.reply?.at, 'flashbad', 1100); log(`  ✕ ${r.message}`, 'bad'); return; }
    flash(src.id, 'flash', 1100);
    log(`  ✓ ${r.message}: routers crossed=${r.routersCrossed}`, 'ok');
  } catch (e) {
    log(`  ✕ Engine error: ${e}`, 'bad');
  } finally {
    app.busy = false;
  }
}

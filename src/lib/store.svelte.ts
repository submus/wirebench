import type { Device, Kind, Link, Network } from './types';
import { TYPES, isHost } from './devices';
import { validIp } from './ip';
import { ping as enginePing } from './engine';
import { normalizeNet } from './normalize';

export type Selection = { kind: 'dev' | 'link'; id: string } | null;
export type LogLine = { t: string; msg: string; cls: 'ok' | 'bad' | 'info' | 'warn' };
export type Packet = { id: number; x: number; y: number; color: string };

const STORAGE = 'wirebench';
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
});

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

/* ---------- persistence, log, toast ---------- */
let saveT: ReturnType<typeof setTimeout>;
export function save() {
  clearTimeout(saveT);
  saveT = setTimeout(() => { try { localStorage.setItem(STORAGE, JSON.stringify($state.snapshot(app.net))); } catch { /* ignore */ } }, 150);
}
export function log(msg: string, cls: LogLine['cls'] = 'info') {
  app.logs.push({ t: new Date().toTimeString().slice(0, 8), msg, cls });
}
let toastT: ReturnType<typeof setTimeout>;
export function toast(m: string) {
  app.toast = m; clearTimeout(toastT); toastT = setTimeout(() => (app.toast = ''), 2200);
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
  app.sel = { kind: 'dev', id: d.id };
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
  app.net = emptyNet(); app.sel = null; save(); log('Canvas cleared');
}
export function replaceNet(n: Network) { app.net = normalizeNet({ ...n, seq: n.seq ?? {} }); app.sel = null; save(); }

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
  app.sel = null; save();
  app.ping = { from: pc1.id, to: '10.0.0.10' };
  log('Loaded example: two networks joined by R-1. PC-4 has no gateway on purpose, so its replies fail. Try fixing it.', 'warn');
}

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
    const r = await enginePing($state.snapshot(app.net) as Network, src.id, dstIp);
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

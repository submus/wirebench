// Per-device terminal: commands run in the Rust engine (crates/netsim/src/cli.rs);
// this file keeps each device's scrollback and applies what a command changes
// (configuration, a DHCP lease, learned tables) and plays its packets on the canvas.
import type { CliAnim, CliLine, CliOutput, CliSession, Device, Lease, Network } from './types';
import { app, dev, learned, save, log, animate, flash } from './store.svelte';
import { runCommand } from './engine';
import { load as loadSteps, playThrough } from './sim.svelte';

export type TermLine = CliLine | { text: string; cls: 'prompt' };

export const term = $state({
  open: false,
  devId: '',
  busy: false,
  /** Scrollback per device id. */
  screens: {} as Record<string, TermLine[]>,
  /** Configuration mode per device id (see CliSession). */
  modes: {} as Record<string, string>,
});

const history: string[] = [];
export const getHistory = () => history;

export function prompt(d: Device) {
  if (d.type !== 'router' && d.type !== 'switch') return `${d.name}>`;
  const mode = term.modes[d.id] ?? '';
  const where = mode.startsWith('if:') ? '(config-if)' : mode.startsWith('pool:') ? '(config-dhcp)' : mode ? '(config)' : '';
  return `${d.name}${where}#`;
}

export function openTerminal(id: string) {
  const d = dev(id);
  if (!d) return;
  term.devId = id;
  term.open = true;
  app.sel = { kind: 'dev', id };
  term.screens[id] ??= [{ text: `${d.name} terminal. Type help for commands.`, cls: 'hint' }];
}

const COLORS: Record<CliAnim['kind'], string> = {
  request: 'var(--pkt)', reply: 'var(--ok)', fail: 'var(--bad)', dhcp: 'var(--accent)', dns: 'var(--srv)',
};

async function play(out: CliOutput, devId: string, net: Network) {
  for (const a of out.anims) {
    await animate(a.path, COLORS[a.kind]);
    if (a.kind === 'fail') flash(a.path[a.path.length - 1], 'flashbad', 1100);
  }
  // A ping plays in the step-through view, which stays open afterwards so you can step back through it.
  const w = out.walkthrough;
  if (w?.steps.length) {
    loadSteps(w, devId, w.steps[0].dstIp, net);
    await playThrough();
  }
}

export function applyLease(d: Device, l: Lease) {
  d.dhcp = true;
  d.ifaces.eth0.ip = l.ip;
  d.ifaces.eth0.prefix = l.prefix;
  d.gw = l.gateway;
  d.dns = l.dns;
  save();
  log(`${d.name}: DHCP lease ${l.ip}/${l.prefix} from ${l.server}${l.relay ? ` (relayed by ${l.relay})` : ''}`, 'ok');
}

export function releaseLease(d: Device) {
  d.ifaces.eth0.ip = ''; d.gw = ''; d.dns = '';
  save();
  log(`${d.name}: DHCP address released`);
}

/** Store a configuration typed in the terminal. It goes through save(), so undo takes it back. */
function applyConfig(d: Device, c: NonNullable<CliOutput['device']>) {
  const { name, ifaces, gw, routes, dhcp, dns, pools, records } = c;
  Object.assign(d, { name, ifaces, gw, routes, dhcp, dns, pools, records });
  save();
}

/** Run `line` on device `id`. With `quiet`, nothing is printed to the terminal (used by the DHCP switch in the inspector). */
export async function exec(id: string, line: string, quiet = false) {
  const d = dev(id);
  if (!d || term.busy) return;
  const screen = (term.screens[id] ??= []);
  if (!quiet) {
    screen.push({ text: `${prompt(d)} ${line}`, cls: 'prompt' });
    if (line.trim() && history[history.length - 1] !== line) history.push(line);
  }
  if (!line.trim()) return;
  term.busy = true;
  try {
    const net = $state.snapshot(app.net) as Network;
    const session: CliSession = { mode: term.modes[id] ?? '', tables: $state.snapshot(learned.tables) as CliSession['tables'] };
    const out = await runCommand(net, id, line, session);
    if (out.mode !== undefined) term.modes[id] = out.mode;
    if (out.device) applyConfig(d, out.device);
    if (out.tables) learned.tables = out.tables;
    if (out.clear) { term.screens[id] = []; return; }
    if (out.lease) applyLease(d, out.lease);
    if (out.release) releaseLease(d);
    if (quiet) {
      const why = out.lines.find((l) => l.cls === 'hint')?.text.replace(/^Why: /, '') ?? out.lines[0]?.text;
      if (!out.lease && why) log(`${d.name}: DHCP failed. ${why}`, 'bad');
      await play(out, id, net);
      return;
    }
    // Packets first, so the answer appears as the reply lands.
    await play(out, id, net);
    screen.push(...out.lines);
  } catch (e) {
    screen.push({ text: `Engine error: ${e}`, cls: 'bad' });
  } finally {
    term.busy = false;
  }
}

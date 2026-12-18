// Guided labs: open a lab file, keep its goals checked as the learner works,
// and show its instructions and PDF worksheet beside the canvas.
import type { Goal, GoalResult, Lab, Network } from './types';
import { app, log, replaceNet, toast } from './store.svelte';
import { TYPES } from './devices';
import { checkGoals } from './engine';
import { normalizeNet } from './normalize';

const LAB_KEY = 'wirebench-lab';
const SANDBOX_KEY = 'wirebench-sandbox';
/** data: URL PDFs bigger than this are not kept in localStorage; the learner reopens them. */
const MAX_STORED_PDF = 1_500_000;

/** Labs that ship with the app, in public/labs/. */
export const BUILTIN_LABS = [
  { file: 'branch-office-troubleshoot.wblab', title: 'Troubleshoot a branch office', level: 'Beginner', minutes: 25,
    summary: 'Staff cannot reach the company web server. Find the cabling, addressing and routing faults and fix them.' },
  { file: 'office-vlans-dhcp-dns.wblab', title: 'Split an office into VLANs', level: 'Intermediate', minutes: 30,
    summary: 'Put staff and guests in separate VLANs, route between them on one cable, and get DHCP and DNS working across the router.' },
];

export const lab = $state({
  def: null as Lab | null,
  results: [] as GoalResult[],
  answers: {} as Record<string, string>,
  /** Panel visibility and tab. The panel also opens for a PDF on its own, without a lab. */
  open: false,
  tab: 'guide' as 'guide' | 'pdf',
  width: Number(localStorage.getItem('wirebench-lab-width')) || 420,
  pdfName: '',
  /** Bumped whenever a new PDF is loaded, so the viewer re-renders. */
  pdfRev: 0,
  pdfMissing: false,
  completed: false,
  picker: false,
});

/** Raw PDF bytes live outside $state: they can be megabytes. */
let pdfBytes: Uint8Array | null = null;
export const getPdf = () => pdfBytes;

function setPdf(bytes: Uint8Array | null, name: string) {
  pdfBytes = bytes; lab.pdfName = name; lab.pdfRev++; lab.pdfMissing = false;
}

function dataUrlBytes(u: string) {
  const b64 = u.slice(u.indexOf(',') + 1);
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

async function loadLabPdf(def: Lab) {
  setPdf(null, '');
  if (!def.pdf) return;
  if (def.pdf.startsWith('missing:')) { lab.pdfMissing = true; return; }
  try {
    if (def.pdf.startsWith('data:')) return setPdf(dataUrlBytes(def.pdf), `${def.title}.pdf`);
    if (/^(https?:)?\/\//i.test(def.pdf)) throw new Error('remote PDFs are not loaded');
    const r = await fetch(def.pdf.replace(/^\/+/, ''));
    if (!r.ok) throw new Error(String(r.status));
    setPdf(new Uint8Array(await r.arrayBuffer()), def.pdf.split('/').pop() || 'worksheet.pdf');
  } catch {
    lab.pdfMissing = true;
  }
}

/** Make sure every device has every port, as the UI expects. */
function normalize(n: Network): Network {
  normalizeNet(n);
  return { devices: n.devices, links: n.links, seq: n.seq ?? {} };
}

/** Validate a parsed lab file. Throws a message the learner can read. */
export function parseLab(v: unknown): Lab {
  const l = v as Lab;
  if (!l || l.format !== 'wirebench-lab') throw new Error('This is not a Wirebench lab file');
  if (l.version !== 1) throw new Error(`Lab format version ${l.version} is not supported by this version of Wirebench`);
  if (!l.title || !Array.isArray(l.goals) || !l.network?.devices || !l.network?.links) throw new Error('The lab file is missing its title, goals or network');
  if (l.network.devices.some((d) => !(d.type in TYPES))) throw new Error('The lab uses a device type this version does not know');
  l.id ||= l.title.toLowerCase().replace(/[^a-z0-9]+/g, '-');
  l.instructions ??= '';
  l.questions ??= [];
  return l;
}

function persist() {
  if (!lab.def) { localStorage.removeItem(LAB_KEY); return; }
  const def = $state.snapshot(lab.def) as Lab;
  if (def.pdf?.startsWith('data:') && def.pdf.length > MAX_STORED_PDF) def.pdf = 'missing:';
  try { localStorage.setItem(LAB_KEY, JSON.stringify({ def, answers: lab.answers })); } catch { /* storage full: progress still lives in memory */ }
}
let persistT: ReturnType<typeof setTimeout>;
export function saveAnswers() { clearTimeout(persistT); persistT = setTimeout(persist, 300); }

export function startLab(def: Lab, answers: Record<string, string> = {}, resume = false) {
  if (!lab.def && !resume) {
    // Keep the learner's own canvas so leaving the lab brings it back.
    try { localStorage.setItem(SANDBOX_KEY, JSON.stringify($state.snapshot(app.net))); } catch { /* ignore */ }
  }
  lab.def = def; lab.answers = answers; lab.results = []; lab.completed = false;
  lab.open = true; lab.tab = 'guide'; lab.picker = false;
  if (!resume) { replaceNet(normalize(structuredClone(def.network)), def.title); app.ping = { from: '', to: '' }; }
  loadLabPdf(def);
  persist();
  if (!resume) log(`Started lab: ${def.title}. ${def.goals.length} goals to reach.`, 'warn');
}

export async function openBuiltin(file: string) {
  try {
    const r = await fetch(`labs/${file}`);
    startLab(parseLab(await r.json()));
  } catch (e) { toast(`Could not open the lab: ${(e as Error).message}`); }
}

export async function openFile(f: File) {
  try {
    if (f.type === 'application/pdf' || /\.pdf$/i.test(f.name)) {
      setPdf(new Uint8Array(await f.arrayBuffer()), f.name);
      lab.open = true; lab.tab = 'pdf'; lab.picker = false;
      log(`Opened ${f.name}`);
      return;
    }
    startLab(parseLab(JSON.parse(await f.text())));
  } catch (e) { toast(e instanceof SyntaxError ? 'That file is not a Wirebench lab' : (e as Error).message); }
}

export function resetLab() {
  if (!lab.def) return;
  replaceNet(normalize(structuredClone($state.snapshot(lab.def.network) as Network)));
  lab.completed = false;
  log(`Lab reset to its starting network`, 'warn');
}

export function exitLab() {
  if (lab.def) {
    try {
      const s = JSON.parse(localStorage.getItem(SANDBOX_KEY) || 'null');
      replaceNet(s?.devices ? s : { devices: [], links: [], seq: {} });
    } catch { replaceNet({ devices: [], links: [], seq: {} }); }
    localStorage.removeItem(SANDBOX_KEY);
    log(`Left lab: ${lab.def.title}`);
  }
  lab.def = null; lab.results = []; lab.answers = {}; lab.open = false; lab.completed = false;
  setPdf(null, '');
  persist();
}

/** Re-check goals. Called (debounced) whenever the network changes. */
let checkSeq = 0;
export async function recheck() {
  if (!lab.def) return;
  const seq = ++checkSeq;
  try {
    const r = await checkGoals($state.snapshot(app.net) as Network, $state.snapshot(lab.def.goals) as Goal[]);
    if (seq !== checkSeq || !lab.def) return;
    lab.results = r;
    const done = r.length > 0 && r.every((g) => g.ok);
    if (done && !lab.completed) { log(`✓ Lab complete: every goal is met.`, 'ok'); toast('Lab complete. Nice work!'); }
    lab.completed = done;
  } catch (e) { log(`  ✕ Could not check goals: ${e}`, 'bad'); }
}

export function setWidth(w: number) {
  lab.width = Math.round(Math.min(900, Math.max(300, w)));
  try { localStorage.setItem('wirebench-lab-width', String(lab.width)); } catch { /* ignore */ }
}

/** Resume a lab after a reload. The network itself is restored by the main store. */
export function restoreLab() {
  try {
    const s = JSON.parse(localStorage.getItem(LAB_KEY) || 'null');
    if (s?.def) startLab(parseLab(s.def), s.answers ?? {}, true);
  } catch { localStorage.removeItem(LAB_KEY); }
}

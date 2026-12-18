// Save and open topology files (.wbnet).
// Desktop: native file dialogs, and Ctrl+S writes back to the same file.
// Browser: the File System Access API where the browser has it (Chrome, Edge),
// otherwise a download and a file picker.
import { app, currentJson, doc, flush, log, markSaved, replaceNet, toast } from './store.svelte';
import { askUser } from './dialog.svelte';
import { isDesktop } from './engine';
import { lab, exitLab } from './lab.svelte';
import { TYPES } from './devices';
import type { Network } from './types';

export const EXT = 'wbnet';
const FORMAT = 'wirebench-network';

interface NetFile { format: typeof FORMAT; version: 1; network: Network; view?: { x: number; y: number; z: number } }

// Browser file handle for the open document, so Save writes back to it.
type Handle = { name: string; createWritable(): Promise<{ write(s: string): Promise<void>; close(): Promise<void> }>; getFile(): Promise<File> };
let handle: Handle | null = null;
type Picker = (o: object) => Promise<unknown>;
const w = window as unknown as { showSaveFilePicker?: Picker; showOpenFilePicker?: Picker };
const pickerTypes = [{ description: 'Wirebench network', accept: { 'application/json': ['.wbnet', '.json'] } }];

export function serialize(): string {
  const file: NetFile = { format: FORMAT, version: 1, network: JSON.parse(currentJson()), view: { ...app.view } };
  return JSON.stringify(file, null, 2);
}

/** Read a .wbnet file, or a bare network exported by older versions. */
export function parseNetFile(text: string): { network: Network; view?: NetFile['view'] } {
  let data: unknown;
  try { data = JSON.parse(text); } catch { throw new Error('That file is not a Wirebench network'); }
  const f = data as Omit<Partial<NetFile>, 'format'> & Partial<Network> & { format?: string };
  if (f.format === 'wirebench-lab') throw new Error('That is a lab file. Open it from Labs.');
  const net = (f.format === FORMAT ? f.network : f) as Network | undefined;
  if (!net || !Array.isArray(net.devices) || !Array.isArray(net.links)) throw new Error('That file is not a Wirebench network');
  if (net.devices.some((d) => !(d.type in TYPES))) throw new Error('The file uses a device type this version does not know');
  const ids = new Set(net.devices.map((d) => d.id));
  net.links = net.links.filter((l) => ids.has(l.a?.dev) && ids.has(l.b?.dev));
  net.devices.forEach((d) => { d.routes ??= []; d.gw ??= ''; d.ifaces ??= {}; });
  return { network: { ...net, seq: net.seq ?? {} }, view: f.format === FORMAT ? f.view : undefined };
}

const baseName = (p: string) => p.split(/[\\/]/).pop() || p;
const stripExt = (n: string) => n.replace(/\.(wbnet|json)$/i, '');
const suggested = () => `${doc.name === 'Untitled' ? 'network' : stripExt(doc.name)}.${EXT}`;

/** Ask to save unsaved changes. Returns false if the user cancelled. */
async function confirmDiscard(action: string): Promise<boolean> {
  flush();
  if (!doc.dirty || !app.net.devices.length) return true;
  const c = await askUser(`Save changes to ${doc.name}?`, `Your changes will be lost if you ${action} without saving.`, [
    { label: 'Cancel', value: 'cancel' },
    { label: "Don't save", value: 'discard', danger: true },
    { label: 'Save', value: 'save', primary: true },
  ]);
  if (c === 'cancel') return false;
  if (c === 'save') return saveDoc();
  return true;
}

function leaveLab() { if (lab.def) exitLab(); }

export async function newDoc(): Promise<boolean> {
  if (!(await confirmDiscard('start a new network'))) return false;
  leaveLab();
  handle = null;
  replaceNet({ devices: [], links: [], seq: {} });
  log('New network');
  return true;
}

/** Returns the saved view, if the file had one, so the caller can restore or fit it. */
export async function openDoc(): Promise<{ view?: NetFile['view'] } | null> {
  if (!(await confirmDiscard('open another file'))) return null;
  try {
    let text: string, name: string, path: string | null = null, h: Handle | null = null;
    if (isDesktop) {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const p = await open({ multiple: false, directory: false, filters: [{ name: 'Wirebench network', extensions: [EXT, 'json'] }] });
      if (!p || Array.isArray(p)) return null;
      const { invoke } = await import('@tauri-apps/api/core');
      text = await invoke<string>('read_text_file', { path: p });
      path = p; name = baseName(p);
    } else if (w.showOpenFilePicker) {
      const [fh] = (await w.showOpenFilePicker({ types: pickerTypes })) as Handle[];
      const f = await fh.getFile(); text = await f.text(); name = f.name; h = fh;
    } else {
      const f = await pickFileFallback(); if (!f) return null;
      text = await f.text(); name = f.name;
    }
    return loadText(text, name, path, h);
  } catch (e) {
    if ((e as Error)?.name === 'AbortError') return null;
    toast((e as Error).message || String(e)); return null;
  }
}

/** Open a file that was dropped on the window or picked elsewhere. */
export async function openDropped(f: File) {
  if (!(await confirmDiscard('open another file'))) return null;
  try { return loadText(await f.text(), f.name, null, null); }
  catch (e) { toast((e as Error).message); return null; }
}

function loadText(text: string, name: string, path: string | null, h: Handle | null) {
  const { network, view } = parseNetFile(text);
  leaveLab();
  handle = h;
  replaceNet(network, name, path ?? (h ? name : null));
  log(`Opened ${name}`);
  return { view };
}

/** Save to the current file, or ask where when there is none (or `as` is set). */
export async function saveDoc(as = false): Promise<boolean> {
  const text = serialize();
  try {
    if (isDesktop) {
      let p = !as ? doc.path : null;
      if (!p) {
        const { save } = await import('@tauri-apps/plugin-dialog');
        p = await save({ defaultPath: suggested(), filters: [{ name: 'Wirebench network', extensions: [EXT] }] });
        if (!p) return false;
      }
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('write_text_file', { path: p, contents: text });
      markSaved(baseName(p), p);
    } else if (w.showSaveFilePicker) {
      if (as || !handle) handle = (await w.showSaveFilePicker({ suggestedName: suggested(), types: pickerTypes })) as Handle;
      const s = await handle.createWritable(); await s.write(text); await s.close();
      markSaved(handle.name, handle.name);
    } else {
      const name = suggested();
      const a = document.createElement('a');
      a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
      a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000);
      markSaved(name, null);
    }
    toast(`Saved ${doc.name}`);
    return true;
  } catch (e) {
    if ((e as Error)?.name === 'AbortError') return false;
    toast(`Could not save: ${(e as Error).message || e}`); return false;
  }
}

function pickFileFallback(): Promise<File | null> {
  return new Promise((res) => {
    const i = document.createElement('input');
    i.type = 'file'; i.accept = `.${EXT},.json,application/json`;
    i.onchange = () => res(i.files?.[0] ?? null);
    i.oncancel = () => res(null);
    i.click();
  });
}

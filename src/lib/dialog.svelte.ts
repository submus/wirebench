// A small in-app question dialog, so it looks the same in the browser and the desktop app.
export type Choice = { label: string; value: string; primary?: boolean; danger?: boolean };

export const ask = $state({ open: false, title: '', body: '', choices: [] as Choice[] });
let resolver: ((v: string) => void) | null = null;

export function askUser(title: string, body: string, choices: Choice[]): Promise<string> {
  resolver?.('cancel');
  Object.assign(ask, { open: true, title, body, choices });
  return new Promise((res) => (resolver = res));
}
export function answer(value: string) {
  ask.open = false;
  const r = resolver; resolver = null; r?.(value);
}

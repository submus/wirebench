// Input validation only. Routing decisions live in the Rust engine.
export function ipInt(ip: string): number | null {
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec((ip || '').trim());
  if (!m) return null;
  const p = m.slice(1).map(Number);
  if (p.some((n) => n > 255)) return null;
  return ((p[0] << 24) >>> 0) + (p[1] << 16) + (p[2] << 8) + p[3];
}
export const validIp = (ip: string) => ipInt(ip) !== null;
export const maskInt = (p: number) => (p === 0 ? 0 : (0xffffffff << (32 - p)) >>> 0);
export const maskStr = (p: number) => { const n = maskInt(p); return [n >>> 24, (n >> 16) & 255, (n >> 8) & 255, n & 255].join('.'); };
export function netOf(ip: string, p: number) {
  const n = ((ipInt(ip) ?? 0) & maskInt(p)) >>> 0;
  return [n >>> 24, (n >> 16) & 255, (n >> 8) & 255, n & 255].join('.') + '/' + p;
}
export const PREFIXES = Array.from({ length: 31 }, (_, i) => 32 - i).filter((p) => p >= 8);

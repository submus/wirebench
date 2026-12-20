// Optional visitor counting for the public web demo, using GoatCounter
// (https://www.goatcounter.com): no cookies, no personal data, counts unique
// visitors per day. It only turns on when the build sets VITE_GOATCOUNTER_URL,
// e.g. https://YOURCODE.goatcounter.com/count. The GitHub Pages workflow takes it
// from the repository variable GOATCOUNTER_URL (main builds only). Local builds
// and the desktop app never count.
import { isDesktop } from './engine';

export function startAnalytics(): void {
  const endpoint = import.meta.env.VITE_GOATCOUNTER_URL as string | undefined;
  if (!endpoint || isDesktop) return;
  const host = location.hostname;
  if (host === 'localhost' || host === '127.0.0.1' || location.protocol === 'file:') return;

  const s = document.createElement('script');
  s.async = true;
  s.src = 'https://gc.zgo.at/count.js';
  s.dataset.goatcounter = endpoint;
  document.head.appendChild(s);
}

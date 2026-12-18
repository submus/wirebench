import type { Network } from './types';
import { TYPES } from './devices';

/** Fill in fields added after a network was saved (VLANs, DHCP, DNS), so older files keep working. */
export function normalizeNet(n: Network): Network {
  for (const d of n.devices) {
    d.ifaces ??= {};
    for (const p of TYPES[d.type]?.ports ?? []) d.ifaces[p] ??= { ip: '', prefix: 24 };
    d.gw ??= ''; d.routes ??= [];
    d.dhcp ??= false; d.dns ??= ''; d.pools ??= []; d.records ??= [];
  }
  return n;
}

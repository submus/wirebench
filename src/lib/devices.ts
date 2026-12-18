import type { Kind } from './types';

export const ICONS: Record<Kind, string> = {
  pc: '<rect x="5" y="6" width="22" height="15" rx="2.5" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 26h8M16 21v5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>',
  server: '<rect x="8" y="3.5" width="16" height="25" rx="2.5" fill="none" stroke="currentColor" stroke-width="2"/><path d="M8 11.5h16M8 19.5h16" stroke="currentColor" stroke-width="1.6"/><circle cx="12" cy="7.5" r="1.3" fill="currentColor"/><circle cx="12" cy="15.5" r="1.3" fill="currentColor"/><circle cx="12" cy="23.5" r="1.3" fill="currentColor"/><path d="M16 7.5h5M16 15.5h5M16 23.5h5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>',
  switch: '<rect x="3" y="10" width="26" height="12" rx="3" fill="none" stroke="currentColor" stroke-width="2"/><circle cx="8.5" cy="16" r="1.5" fill="currentColor"/><circle cx="13" cy="16" r="1.5" fill="currentColor"/><circle cx="17.5" cy="16" r="1.5" fill="currentColor"/><path d="M22 14.5h4M22 17.5h4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>',
  router: '<circle cx="16" cy="16" r="11" fill="none" stroke="currentColor" stroke-width="2"/><path d="M16 9v14M9 16h14M13 11.5l3-2.5 3 2.5M13 20.5l3 2.5 3-2.5M11.5 13l-2.5 3 2.5 3M20.5 13l2.5 3-2.5 3" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>',
};

// Port names must match `netsim::ports` in Rust.
export const TYPES: Record<Kind, { label: string; prefix: string; color: string; ports: string[]; portLabel: (p: string) => string }> = {
  pc: { label: 'PC', prefix: 'PC', color: 'var(--pc)', ports: ['eth0'], portLabel: (p) => p },
  server: { label: 'Server', prefix: 'SRV', color: 'var(--srv)', ports: ['eth0'], portLabel: (p) => p },
  switch: { label: 'Switch', prefix: 'SW', color: 'var(--sw)', ports: Array.from({ length: 8 }, (_, i) => 'p' + (i + 1)), portLabel: (p) => 'port ' + p.slice(1) },
  router: { label: 'Router', prefix: 'R', color: 'var(--rt)', ports: ['g0', 'g1', 'g2', 'g3'], portLabel: (p) => 'gi0/' + p.slice(1) },
};

export const NW = 150, NH = 62;

/** Hosts have one interface (eth0), a gateway, and can use DHCP and DNS. */
export const isHost = (k: Kind) => k === 'pc' || k === 'server';

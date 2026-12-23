# Wirebench

A simplified, dark-mode-first network sandbox. Drag in PCs, servers, switches and routers,
cable them, set IP addresses, and watch pings travel hop by hop.

**Live demo:** https://submus.github.io/wirebench/

## What it simulates

- **Switches with VLANs**: each port is an access port (one VLAN) or a trunk (several VLANs, 802.1Q tagged, with an allowed list and native VLAN).
- **Routers**: interface addresses, VLAN sub-interfaces (router on a stick), shutting interfaces down, static and default routes.
- **DHCP**: routers and servers hand out addresses from pools; a router relays requests to a server on another network with a helper address.
- **DNS**: servers answer for names; hosts look them up through the network.
- **A terminal on every device** (select it and press `T`): `ping`, `tracert`, `ipconfig /renew`, `nslookup` on PCs and servers; `show ip route`, `show ip interface brief`, `show dhcp`, `show running-config` on routers; `show vlan`, `show interfaces trunk` on switches. Words can be shortened (`sh ip ro`), and failures print a *Why:* line explaining what went wrong.
- **Typed configuration**: `configure terminal` on a router or switch sets up interfaces, sub-interfaces, VLANs, trunks, static routes and DHCP pools; `ipconfig <ip> <mask> <gateway>` does it for a PC. Changes show on the canvas at once and can be undone. `show running-config` prints commands you can paste into another device.
- **ARP and MAC tables** that fill up as traffic flows: `arp -a` on PCs and servers, `show arp` on routers, `show mac address-table` on switches.

## How it is built

| Part | Tech | Where |
|---|---|---|
| Simulation engine | Rust | `crates/netsim` (with tests) |
| Desktop app | Tauri 2 (Rust) | `src-tauri` |
| Browser build | Same Rust engine compiled to WebAssembly | `crates/netsim-wasm` |
| UI | Svelte 5 + TypeScript + Vite | `src` |
| Labs | `.wblab` files + goal checks in the engine | `public/labs`, `crates/netsim/src/lab.rs` |

The UI sends the network to the engine and gets back the path each packet takes
and, if it fails, why. On desktop it calls Rust natively through Tauri; in the
browser it calls the WebAssembly build. Same engine, same answers.

## Prerequisites
- Node.js 20+
- Rust (https://rustup.rs) with the WebAssembly target: `rustup target add wasm32-unknown-unknown`
- wasm-pack: `npm i -g wasm-pack` (or `cargo install wasm-pack`)
- For the desktop app, Tauri's OS prerequisites: https://v2.tauri.app/start/prerequisites/
  (macOS: Xcode command line tools. Windows: WebView2 + MSVC build tools. Linux: webkit2gtk 4.1.)

## Run
```bash
npm install
npm run desktop        # desktop app in dev mode
npm run desktop:build  # installers for your OS (in target/release/bundle)
npm run dev            # browser version at http://localhost:1420
npm run build          # static browser build in dist/
npm test               # Rust engine tests
npm run check          # Svelte + TypeScript type check
```

## Try it
1. Click **Load example**: two networks joined by router R-1.
2. Ping `10.0.0.10` from PC-1. The amber packet goes out, the green reply comes back.
3. Ping `10.0.0.11` (PC-4). The reply fails because PC-4 has no gateway. Select PC-4, set gateway `10.0.0.1`, try again.

4. Click **Step through** instead of Send ping to follow the packet one hop at a time. Play, pause or step
   with the controls on the canvas (`P` plays or pauses, `←` `→` step, `Esc` closes). Each step says what the device did and
   why: which network or static route a router matched, which ports a switch used, and the TTL. The
   **Packet hops** tab under the canvas lists every step; click one to jump to it. A `ping` typed in a
   device's terminal plays the same way, and the controls stay open so you can step back through it.

Shortcuts: `T` opens the terminal for the selected device. Editing: drag empty space to box-select, Shift+click to add to the selection, Space+drag or right-drag to pan, scroll to zoom. Undo/redo (`Ctrl+Z` / `Ctrl+Y`), copy/cut/paste/duplicate (`Ctrl+C/X/V/D`), arrow keys nudge, `F` fits, `M` toggles the overview map. Press `?` in the app for the full list.

Files: **File › Save** writes a `.wbnet` file (`Ctrl+S`). In the desktop app and in Chrome/Edge, later saves go back to the same file; other browsers download it. **File › Open** (`Ctrl+O`) or dropping a file on the canvas opens it. Older `network.wirebench.json` exports still open. The canvas is also autosaved in the browser, so a reload keeps your work.

## Labs
Click **Labs** to open a guided exercise. The lab panel shows the instructions, a PDF
worksheet, goals that tick themselves off as you fix the network, and questions to answer.
Progress and answers survive a reload, and **Leave lab** brings your own canvas back.
**Split an office into VLANs** walks through VLANs, router on a stick, DHCP relay and DNS.
You can also open any PDF to read beside the canvas. Lab file format: [docs/labs.md](docs/labs.md).

## What the engine models
- Layer 2: switches flood within a segment (loops in switch cabling are handled).
- Layer 3: PCs have one interface and a default gateway. Routers have four interfaces, connected networks, and static routes (longest prefix wins, `0.0.0.0/0` for default).
- Pings check both the request and the reply path, so a missing gateway on the far side shows up as a timeout, like on real networks.
- TTL stops routing loops.
- Step-through mode gets every hop from the engine (`crates/netsim/src/hops.rs`), so the explanation always matches the result.

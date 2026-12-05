# Wirebench (working name)

A simplified, dark-mode-first network sandbox. Drag in PCs, switches and routers,
cable them, set IP addresses, and watch pings travel hop by hop.

## How it is built

| Part | Tech | Where |
|---|---|---|
| Simulation engine | Rust | `crates/netsim` (with tests) |
| Desktop app | Tauri 2 (Rust) | `src-tauri` |
| Browser build | Same Rust engine compiled to WebAssembly | `crates/netsim-wasm` |
| UI | Svelte 5 + TypeScript + Vite | `src` |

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

Shortcuts: `C` cable mode, `V` select, `Del` remove, `Esc` cancel, scroll to zoom, drag empty space to pan.

## What the engine models
- Layer 2: switches flood within a segment (loops in switch cabling are handled).
- Layer 3: PCs have one interface and a default gateway. Routers have four interfaces, connected networks, and static routes (longest prefix wins, `0.0.0.0/0` for default).
- Pings check both the request and the reply path, so a missing gateway on the far side shows up as a timeout, like on real networks.
- TTL stops routing loops.

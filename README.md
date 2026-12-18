# Wirebench

A simplified, dark-mode-first network sandbox. Drag in PCs, switches and routers,
cable them, set IP addresses, and watch pings travel hop by hop.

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
   with the controls on the canvas (`Space`, `←`, `→`, `Esc` to close). Each step says what the device did and
   why: which network or static route a router matched, which ports a switch used, and the TTL. The
   **Packet hops** tab under the canvas lists every step; click one to jump to it.

Shortcuts: `C` cable mode, `V` select, `Del` remove, `Esc` cancel, scroll to zoom, drag empty space to pan.

## Labs
Click **Labs** to open a guided exercise. The lab panel shows the instructions, a PDF
worksheet, goals that tick themselves off as you fix the network, and questions to answer.
Progress and answers survive a reload, and **Leave lab** brings your own canvas back.
You can also open any PDF to read beside the canvas. Lab file format: [docs/labs.md](docs/labs.md).

## What the engine models
- Layer 2: switches flood within a segment (loops in switch cabling are handled).
- Layer 3: PCs have one interface and a default gateway. Routers have four interfaces, connected networks, and static routes (longest prefix wins, `0.0.0.0/0` for default).
- Pings check both the request and the reply path, so a missing gateway on the far side shows up as a timeout, like on real networks.
- TTL stops routing loops.
- Step-through mode gets every hop from the engine (`crates/netsim/src/hops.rs`), so the explanation always matches the result.

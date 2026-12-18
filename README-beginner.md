# Wirebench: beginner install guide

This guide takes you from a fresh computer to a running Wirebench, one step at a time.
You don't need to know Rust or JavaScript. You'll copy a few commands into a terminal,
wait for them to finish, and the app opens.

There are two ways to run Wirebench:

- **Desktop app**: a normal window on your computer. Needs the most setup (Steps 1 to 5).
- **Browser version**: runs in Chrome, Edge, Firefox or Safari at a local address. Needs a bit less (skip Step 3).

Plan on 20 to 40 minutes the first time, mostly waiting for downloads. After that, starting the app takes seconds.

---

## Before you start: open a terminal

Every command in this guide goes into a terminal. Type or paste it, press **Enter**, and wait until
the prompt comes back before the next one.

| System | How to open a terminal |
|---|---|
| macOS | Press `Cmd + Space`, type **Terminal**, press Enter. |
| Windows | Open the Start menu, type **PowerShell**, open **Windows PowerShell**. |
| Linux | Press `Ctrl + Alt + T`, or find **Terminal** in your apps. |

> **Tip:** After you install a new tool, close the terminal and open a new one. A terminal only
> notices new tools when it starts.

---

## Step 1: Install Node.js

Node.js runs the user interface tools.

1. Go to <https://nodejs.org> and download the **LTS** version for your system.
2. Run the installer and accept the defaults.
3. Open a **new** terminal and check it worked:

   ```bash
   node -v
   ```

   You should see something like `v22.12.0` or higher (any `v20.19` or newer is fine).

On Linux you can also use your package manager or [nvm](https://github.com/nvm-sh/nvm), as long as the version is 20.19 or newer.

---

## Step 2: Install Rust

Rust builds the simulation engine.

**macOS and Linux:** paste this into the terminal, then press Enter when it asks which installation to use (option 1, the default):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Windows:** go to <https://rustup.rs>, download **rustup-init.exe** and run it. When it asks, choose the
default installation. (It should say `x86_64-pc-windows-msvc`, or `aarch64-pc-windows-msvc` on ARM laptops.
If it says it needs the Visual Studio C++ build tools, do Step 3 first and come back.)

Open a **new** terminal and check:

```bash
cargo --version
```

Then add the WebAssembly target (this lets the same engine run in a browser) and install wasm-pack:

```bash
rustup target add wasm32-unknown-unknown
npm install -g wasm-pack
```

> **macOS/Linux:** if `npm install -g` says *permission denied*, run `cargo install wasm-pack` instead.
> It takes a few minutes but needs no admin rights.

Check it:

```bash
wasm-pack --version
```

---

## Step 3: Install the desktop app's system tools

Skip this step if you only want the browser version.

### macOS

Install Apple's command line tools:

```bash
xcode-select --install
```

A window pops up. Click **Install** and wait. If it says they're already installed, you're done.

### Windows

1. Download the **Microsoft C++ Build Tools** from <https://visualstudio.microsoft.com/visual-cpp-build-tools/>.
2. Run it and tick **Desktop development with C++**, then click **Install**. This is a large download.
3. **WebView2** (the engine that draws the app's window) is already part of Windows 10 (version 1803 or newer)
   and Windows 11. On older systems, download the *Evergreen Bootstrapper* from
   <https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section> and run it.

### Linux

Pick the command for your distribution.

**Ubuntu, Debian, Mint, Pop!_OS:**

```bash
sudo apt update
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

**Fedora:**

```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel libxdo-devel
sudo dnf group install "c-development"
```

**Arch, Manjaro:**

```bash
sudo pacman -S --needed webkit2gtk-4.1 base-devel curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg xdotool
```

Other distributions: see Tauri's list at <https://v2.tauri.app/start/prerequisites/>.

---

## Step 4: Get the Wirebench code

**Option A, with Git** (if `git --version` works in your terminal):

```bash
git clone https://github.com/submus/wirebench.git
cd wirebench
```

The repository is private, so Git may ask you to sign in to GitHub. If you'd rather not deal with that,
use [GitHub Desktop](https://desktop.github.com/) to clone it, or use Option B.

**Option B, without Git:** on the repository page on GitHub, click the green **Code** button, then
**Download ZIP**. Unzip it, then in the terminal go into the folder, for example:

```bash
cd ~/Downloads/wirebench-main
```

(On Windows: `cd $HOME\Downloads\wirebench-main`.)

> **Tip:** you can also type `cd ` (with a space) and drag the folder onto the terminal window to fill in its path.

Now install the project's packages. Do this once, and again whenever you get a newer copy of the code:

```bash
npm install
```

---

## Step 5: Run Wirebench

Make sure your terminal is inside the `wirebench` folder (Step 4).

### Desktop app

```bash
npm run desktop
```

The **first run takes several minutes** because Rust compiles everything. Later runs start in seconds.
A dark Wirebench window opens when it's ready. To quit, close the window, or press `Ctrl + C` in the terminal.

### Browser version

```bash
npm run dev
```

When the terminal shows `http://localhost:1420`, open that address in your browser.
Press `Ctrl + C` in the terminal to stop it.

### Make an installer you can double-click (optional)

```bash
npm run desktop:build
```

This takes a while. When it's done, the installer is in `target/release/bundle/`:

| System | What you get |
|---|---|
| macOS | `macos/Wirebench.app` (drag it to Applications) and a `.dmg` in `dmg/` |
| Windows | `.msi` in `msi/` and `-setup.exe` in `nsis/` |
| Linux | `.deb`, `.rpm` and `.AppImage` in their folders |

After installing, you can open Wirebench like any other app, with no terminal needed.

---

## Your first five minutes

1. Open the **File** menu and click **Load example network**. You get two small networks joined by a router.
2. In the ping card, send a ping from **PC-1** to `10.0.0.10`. Watch the amber packet go out and the green reply come back.
3. Click **Step through** in the ping card to follow the packet one hop at a time, with an explanation at each step.
4. Select a device and press `T` to open its terminal. Try `ipconfig` or `ping 10.0.0.10`.
5. Click **Labs** for guided exercises.

Press `?` in the app for all keyboard shortcuts. The main [README](README.md) explains every feature.

---

## When something goes wrong

| What you see | What to do |
|---|---|
| `command not found` / `is not recognized` for `node`, `npm`, `cargo` or `wasm-pack` | Close the terminal and open a new one. If it still fails, redo that tool's step. |
| `wasm-pack: not found` when running `npm run dev` | Do the last part of Step 2 (`npm install -g wasm-pack` or `cargo install wasm-pack`). |
| `can't find crate for core` / `wasm32-unknown-unknown target may not be installed` | Run `rustup target add wasm32-unknown-unknown`. |
| Vite says your Node.js version is too old | Install the current LTS from <https://nodejs.org> (Step 1). |
| Windows: `linker 'link.exe' not found` | The C++ Build Tools are missing. Do Step 3 for Windows, then open a new terminal. |
| Linux: `webkit2gtk-4.1` or `javascriptcoregtk` not found | Run the Linux command in Step 3 for your distribution. |
| macOS: `xcrun: error: invalid active developer path` | Run `xcode-select --install` (Step 3). |
| `Port 1420 is already in use` | Wirebench is already running in another terminal. Close it, or use that one. |
| `npm install` errors after getting new code | Delete the `node_modules` folder and run `npm install` again. |

Still stuck? Copy the last 20 or so lines from the terminal and include them when you ask for help.

## Updating to a newer version

With Git, in the `wirebench` folder:

```bash
git pull
npm install
npm run desktop
```

Without Git, download the ZIP again (Step 4) and repeat Steps 4 and 5.

---

## Putting it on a server

To host the browser version on your own Debian server as a demo, see [HOSTING.md](HOSTING.md).

# Host the Wirebench web demo on a Debian server

This puts the browser version of Wirebench on your own server, so anyone with the link can try it.
The demo is just files (HTML, JavaScript and the WebAssembly engine). There's no database and
nothing runs on the server except the nginx web server.

Works on Debian 11, 12 and 13, and on Ubuntu 22.04 or newer. Plan on 10 minutes.

You need:

- A Debian server you can log in to with `ssh`, and an account that can use `sudo`.
- Its IP address (for example `203.0.113.25`), or a domain name pointed at it if you want HTTPS.

---

## Step 1: Get the demo bundle

The bundle is one file, `wirebench-demo.tar.gz`. It holds the built site and the installer script.

- **From GitHub:** open the repository's **Actions** tab, click the newest **Web demo bundle** run,
  and download **wirebench-demo** under *Artifacts*. That gives you a `.zip`; unzip it to get
  `wirebench-demo.tar.gz`. A new bundle is built every time `main` changes.
- **Build it yourself:** if you already followed [README-beginner.md](README-beginner.md) on your
  computer, run `bash deploy/make-bundle.sh` in the `wirebench` folder.

## Step 2: Copy it to the server

On **your computer** (Terminal on macOS/Linux, PowerShell on Windows), in the folder that holds the file.
Replace `you` with your user name on the server and `203.0.113.25` with its address:

```bash
scp wirebench-demo.tar.gz you@203.0.113.25:~
```

## Step 3: Install it

Log in to the server and run the installer:

```bash
ssh you@203.0.113.25
tar -xzf wirebench-demo.tar.gz
cd wirebench-demo
sudo bash install-debian.sh
```

It installs nginx if needed, copies the site to `/var/www/wirebench`, and sets nginx up to serve it.
At the end it prints the address, for example:

```
==> Done. Open http://203.0.113.25/ in a browser.
```

Open that address. You should see the canvas and **Rust engine (WebAssembly)** in the top bar.

### Choices

| You want | Run |
|---|---|
| Plain demo on port 80 (default) | `sudo bash install-debian.sh` |
| Port 80 is taken by another site or Apache | `sudo bash install-debian.sh --port 8080` |
| A domain with HTTPS (free certificate from Let's Encrypt) | `sudo bash install-debian.sh --domain demo.example.com --email you@example.com` |

For HTTPS, first point the domain's **A record** at the server's IP and wait until
`ping demo.example.com` shows that IP. Ports 80 and 443 must be open. The certificate renews by itself.

## Updating the demo

Get a new bundle (Step 1), copy it over (Step 2), then on the server:

```bash
rm -rf wirebench-demo
tar -xzf wirebench-demo.tar.gz
cd wirebench-demo
sudo bash install-debian.sh          # add the same --port or --domain you used before
```

`http://your-server/version.txt` shows which commit is live.

## Building on the server instead

If the server has Node.js, Rust and wasm-pack (Steps 1 and 2 of
[README-beginner.md](README-beginner.md)), you can skip the bundle: clone the repository on the server
and run `sudo bash deploy/install-debian.sh` in it. It builds as your normal user, then installs.

## When something goes wrong

| What you see | What to do |
|---|---|
| The page doesn't load at all | Check the server's firewall or your cloud provider's security group allows port 80 (or the port you chose). |
| *another program already uses port 80* | Something else is serving websites. Use `--port 8080`, then open `http://your-ip:8080/`. |
| Page loads but says the engine failed | Run `curl -sI http://localhost/assets/` plus the `.wasm` file name and check it says `Content-Type: application/wasm`. Re-running the installer fixes the nginx config. |
| *certbot couldn't get a certificate* | The domain doesn't point at this server yet, or port 80 is blocked from the internet. |
| Anything else | `sudo nginx -t` checks the config, `sudo journalctl -u nginx -n 50` shows nginx's log. |

---

## Public demo on GitHub Pages

Besides your own server, the GitHub workflow publishes every change to `main` to GitHub Pages, at
`https://submus.github.io/wirebench/`. Only the built site is public; the code stays private.
(GitHub Pages from a private repository needs a paid plan, such as GitHub Pro.)

One-time setup:

1. In the repository on GitHub, open **Settings → Pages**.
2. Under **Build and deployment → Source**, choose **GitHub Actions**.
3. Go to **Actions → Web demo bundle → Run workflow** (on `main`), or merge any change to `main`.

When the run finishes, the *pages* job shows the live link. After that, every merge to `main`
updates the public demo within a few minutes. To use your own domain, add it under
**Settings → Pages → Custom domain**.

## Removing it from your server

```bash
sudo rm /etc/nginx/sites-enabled/wirebench /etc/nginx/sites-available/wirebench
sudo rm -rf /var/www/wirebench
sudo systemctl reload nginx
```

## Visitor stats for the public demo

The demo can count visitors with [GoatCounter](https://www.goatcounter.com),
a free, open-source counter that sets no cookies and stores no personal data.
It shows unique visitors per day, pages, referrers (for example discord.com),
countries, browsers and screen sizes.

1. Sign up at https://www.goatcounter.com/signup and pick a code, e.g. `wirebench`.
   Your dashboard is then at `https://wirebench.goatcounter.com`.
2. In GitHub: Settings → Secrets and variables → Actions → Variables →
   New repository variable. Name `GOATCOUNTER_URL`, value
   `https://wirebench.goatcounter.com/count` (use your own code).
3. Re-run the "Web demo bundle" workflow (Actions → Run workflow on main).

Without the variable nothing is loaded and nothing is counted. The desktop app
and local `npm run dev` never count. Builds from main (including the bundle
artifact) carry the counter, so visits to the LAN server count too; GoatCounter
lets you filter those out by IP in its settings if you like.

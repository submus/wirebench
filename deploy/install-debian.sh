#!/usr/bin/env bash
# Put the Wirebench web demo on a Debian (or Ubuntu) server with nginx.
#
#   sudo bash install-debian.sh                 # inside an unpacked wirebench-demo bundle
#   sudo bash install-debian.sh site.tar.gz     # use a built site packed as .tar.gz
#   sudo bash deploy/install-debian.sh          # inside a clone of the repo: build first
#
# Options (put them after the file name, or alone when building):
#   --port 8080                 listen on another port (default 80)
#   --domain demo.example.com   use this domain name and turn on HTTPS with Let's Encrypt
#   --email you@example.com     email for Let's Encrypt expiry notices (with --domain)
#
# Running it again replaces the demo with the new build. Your nginx settings for
# other sites are not touched.
set -euo pipefail

PORT=80
DOMAIN=""
EMAIL=""
TARBALL=""
WEBROOT=/var/www/wirebench
SITE=/etc/nginx/sites-available/wirebench

say()  { printf '\n\033[1;36m==> %s\033[0m\n' "$*"; }
fail() { printf '\n\033[1;31mError: %s\033[0m\n' "$*" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --port)   PORT="${2:?--port needs a number}"; shift 2 ;;
    --domain) DOMAIN="${2:?--domain needs a name}"; shift 2 ;;
    --email)  EMAIL="${2:?--email needs an address}"; shift 2 ;;
    -h|--help) sed -n '2,16p' "$0"; exit 0 ;;
    -*) fail "unknown option $1 (try --help)" ;;
    *)  TARBALL="$1"; shift ;;
  esac
done

[ "$(id -u)" -eq 0 ] || fail "run this with sudo, for example: sudo bash $0 $*"
command -v apt-get >/dev/null || fail "this script is for Debian or Ubuntu (apt-get not found)"
[[ "$PORT" =~ ^[0-9]+$ ]] || fail "--port must be a number"

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CONF_TEMPLATE="$HERE/nginx-wirebench.conf"
[ -f "$CONF_TEMPLATE" ] || fail "nginx-wirebench.conf must sit next to this script"

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

# 1. Get the built site into $STAGE
if [ -n "$TARBALL" ]; then
  [ -f "$TARBALL" ] || fail "can't find $TARBALL"
  say "Unpacking $TARBALL"
  tar -xzf "$TARBALL" -C "$STAGE"
  # Accept a tarball with or without a top-level dist/ folder.
  if [ ! -f "$STAGE/index.html" ] && [ -f "$STAGE/dist/index.html" ]; then
    mv "$STAGE/dist" "$STAGE/.d" && find "$STAGE/.d" -mindepth 1 -maxdepth 1 -exec mv {} "$STAGE/" \; && rmdir "$STAGE/.d"
  fi
elif [ -f "$HERE/site/index.html" ]; then
  say "Using the ready-made build in $HERE/site"
  cp -a "$HERE/site/." "$STAGE/"
else
  REPO="$(cd "$HERE/.." && pwd)"
  [ -f "$REPO/package.json" ] || fail "no build file given and no Wirebench repo found at $REPO"
  BUILDER="${SUDO_USER:-root}"
  say "Building the web demo in $REPO as $BUILDER (this takes a few minutes the first time)"
  # Build as the normal user so node_modules and target/ aren't owned by root.
  sudo -u "$BUILDER" -H bash -lc '
    set -e
    cd "$1"
    for t in node npm cargo wasm-pack; do
      command -v "$t" >/dev/null || { echo "Missing $t. Follow Steps 1 and 2 of README-beginner.md, then run this again."; exit 1; }
    done
    rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
    npm ci
    npm run build
  ' _ "$REPO"
  cp -a "$REPO/dist/." "$STAGE/"
fi
[ -f "$STAGE/index.html" ] || fail "the build has no index.html, so something went wrong building it"

# 2. nginx
if ! command -v nginx >/dev/null; then
  say "Installing nginx"
  apt-get update -qq
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq nginx
fi

if [ "$PORT" = 80 ] && [ -e /etc/nginx/sites-enabled/default ]; then
  say "Turning off nginx's placeholder 'Welcome to nginx' site (it also uses port 80)"
  rm -f /etc/nginx/sites-enabled/default
fi

if command -v ss >/dev/null && ss -ltnH "sport = :$PORT" | grep -q . && ! ss -ltnpH "sport = :$PORT" | grep -q nginx; then
  fail "another program already uses port $PORT (maybe Apache). Run again with --port 8080, or stop that program."
fi

# 3. Copy the site in
say "Copying the demo to $WEBROOT"
mkdir -p "$WEBROOT"
rsync -a --delete "$STAGE/" "$WEBROOT/" 2>/dev/null || { rm -rf "${WEBROOT:?}"/*; cp -a "$STAGE/." "$WEBROOT/"; }
chown -R root:root "$WEBROOT"
find "$WEBROOT" -type d -exec chmod 755 {} +
find "$WEBROOT" -type f -exec chmod 644 {} +

# 4. Site config
say "Writing $SITE"
sed -e "s|__PORT__|$PORT|g" \
    -e "s|__SERVER_NAME__|${DOMAIN:-_}|g" \
    -e "s|__ROOT__|$WEBROOT|g" "$CONF_TEMPLATE" > "$SITE"
# Servers without IPv6 can't open the [::] listener, so drop it there.
[ -s /proc/net/if_inet6 ] || sed -i '/listen \[::\]/d' "$SITE"
ln -sf "$SITE" /etc/nginx/sites-enabled/wirebench
nginx -t
systemctl enable nginx >/dev/null 2>&1 || true
if systemctl is-active --quiet nginx 2>/dev/null; then systemctl reload nginx
else systemctl start nginx 2>/dev/null || nginx -s reload 2>/dev/null || nginx; fi

# 5. Firewall (only if ufw is installed and on)
if command -v ufw >/dev/null && ufw status | grep -q "Status: active"; then
  say "Opening port $PORT in the ufw firewall"
  ufw allow "$PORT/tcp" >/dev/null
  [ -n "$DOMAIN" ] && ufw allow 443/tcp >/dev/null
fi

# 6. HTTPS
if [ -n "$DOMAIN" ]; then
  say "Getting an HTTPS certificate for $DOMAIN"
  DEBIAN_FRONTEND=noninteractive apt-get install -y -qq certbot python3-certbot-nginx
  if [ -n "$EMAIL" ]; then MAILOPT=(-m "$EMAIL"); else MAILOPT=(--register-unsafely-without-email); fi
  certbot --nginx -d "$DOMAIN" --non-interactive --agree-tos --redirect "${MAILOPT[@]}" \
    || fail "certbot couldn't get a certificate. Check that $DOMAIN points at this server and port 80 is open, then run again."
fi

# 7. Check it answers
CHECK_URL="http://127.0.0.1:$PORT/"
if curl -fsS -o /dev/null -H "Host: ${DOMAIN:-localhost}" "$CHECK_URL" 2>/dev/null || [ -n "$DOMAIN" ]; then
  IP="$(hostname -I 2>/dev/null | awk '{print $1}')"
  if [ -n "$DOMAIN" ]; then URL="https://$DOMAIN/"
  elif [ "$PORT" = 80 ]; then URL="http://${IP:-your-server-ip}/"
  else URL="http://${IP:-your-server-ip}:$PORT/"; fi
  say "Done. Open $URL in a browser."
else
  fail "nginx is running but the demo didn't answer on $CHECK_URL. Run: sudo journalctl -u nginx -n 50"
fi

#!/usr/bin/env bash
# Build the web demo and pack it with the installer into wirebench-demo.tar.gz,
# ready to copy to a server. Run from anywhere: bash deploy/make-bundle.sh
set -euo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO"
[ "${SKIP_BUILD:-}" = 1 ] || { npm ci; npm run build; }
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
mkdir -p "$OUT/wirebench-demo/site"
cp -a dist/. "$OUT/wirebench-demo/site/"
cp deploy/install-debian.sh deploy/nginx-wirebench.conf "$OUT/wirebench-demo/"
git rev-parse --short HEAD > "$OUT/wirebench-demo/site/version.txt" 2>/dev/null || true
tar -czf "$REPO/wirebench-demo.tar.gz" -C "$OUT" wirebench-demo
echo "Made $REPO/wirebench-demo.tar.gz"

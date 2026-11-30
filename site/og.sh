#!/usr/bin/env bash
# Renderiza la tarjeta social a site/og.png (1200×630).
#
# Necesita Playwright con Chromium:
#   python3 -m pip install --user playwright && python3 -m playwright install chromium
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cp "$root/site/og.html" "$work/index.html"
mkdir -p "$work/avatar"
cp "$root/site/assets/logo.webp" "$work/logo.webp"
cp "$root/site/assets/avatar/hello.webp" "$work/avatar/hello.webp"
mkdir -p "$work/fonts"
cp "$root/site/assets/fonts/"*.woff2 "$work/fonts/"

python3 - "$work" "$root/site/og.png" <<'PY'
import sys
from playwright.sync_api import sync_playwright

work, out = sys.argv[1], sys.argv[2]

with sync_playwright() as p:
    browser = p.chromium.launch()
    page = browser.new_page(viewport={"width": 1200, "height": 630}, device_scale_factor=2)
    page.goto(f"file://{work}/index.html", wait_until="load")
    page.wait_for_timeout(350)
    page.screenshot(path=out)
    browser.close()
print("og.png listo")
PY

# 2x y se baja a 1200×630: la tarjeta se ve en pantallas densas.
if command -v magick >/dev/null 2>&1; then
  magick "$root/site/og.png" -resize 1200x630 "$root/site/og.png"
elif command -v convert >/dev/null 2>&1; then
  convert "$root/site/og.png" -resize 1200x630 "$root/site/og.png"
fi

identify "$root/site/og.png" 2>/dev/null || true

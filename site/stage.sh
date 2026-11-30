#!/usr/bin/env bash
# Prepara el sitio de Pages a partir de `site/`, sin tocar `ui/` ni el build de
# Tauri. Uso: ./site/stage.sh [destino]
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-$root/.site-build}"

rm -rf "$out"
mkdir -p "$out"

cp "$root/site/index.html" "$out/"
cp "$root/site/styles.css" "$out/"
cp "$root/site/main.js" "$out/"
cp "$root/site/404.html" "$out/"
cp -R "$root/site/assets" "$out/assets"

if [ -f "$root/site/og.png" ]; then
  cp "$root/site/og.png" "$out/assets/og.png"
else
  echo "aviso: falta site/og.png (la tarjeta social saldrá rota)" >&2
fi

touch "$out/.nojekyll"
echo "sitio listo en $out"

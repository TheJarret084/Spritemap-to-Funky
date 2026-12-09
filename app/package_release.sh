#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

if [[ "${PREFIX:-}" == *com.termux* ]]; then
  CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PREFIX/tmp/spritemap-to-funky-target}"
else
  CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
fi

BIN="$CARGO_TARGET_DIR/release/spritemap_funky"
if [[ ! -f "$BIN" ]]; then
  echo "Binary not found: $BIN"
  echo "Run ./build_Unix.sh first."
  exit 1
fi

mkdir -p dist
OUT_DIR="dist/Spritemap_to_Funky-linux-x64"
rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR"

cp "$BIN" "$OUT_DIR/"
BIN_EXPORT="$(dirname "$BIN")/spritemap_export"
if [[ -f "$BIN_EXPORT" ]]; then
  cp "$BIN_EXPORT" "$OUT_DIR/"
fi
cp -r ui "$OUT_DIR/ui"
rm -rf "$OUT_DIR/ui/.work" "$OUT_DIR/ui/__pycache__"
cp -r assets "$OUT_DIR/assets"
cp README.md "$OUT_DIR/README.md"
cp run_ui.sh "$OUT_DIR/run_ui.sh"
cp how_use_ase_extencion_es.md how_use_ase_extencion_en.md "$OUT_DIR/"
if [[ -f ../LICENSE ]]; then
  cp ../LICENSE "$OUT_DIR/LICENSE"
fi

# El almacenamiento compartido de Termux (/storage) no guarda permisos de
# ejecución. Preparamos el tar en un directorio temporal con permisos
# correctos para que el binario extraído sí se pueda ejecutar.
if [[ -n "${TMPDIR:-}" ]]; then
  STAGE_BASE="$TMPDIR"
elif [[ "${PREFIX:-}" == *com.termux* ]]; then
  STAGE_BASE="$PREFIX/tmp"
else
  STAGE_BASE="/tmp"
fi
STAGE="$(mktemp -d "$STAGE_BASE/spritemap_pkg.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT

STAGE_PKG="$STAGE/Spritemap_to_Funky-linux-x64"
mkdir -p "$STAGE_PKG"
cp -R "$OUT_DIR"/. "$STAGE_PKG"/
chmod -R u+rwX,go+rX "$STAGE_PKG"
chmod 755 "$STAGE_PKG/spritemap_funky" "$STAGE_PKG/run_ui.sh"
if [[ -f "$STAGE_PKG/spritemap_export" ]]; then
  chmod 755 "$STAGE_PKG/spritemap_export"
fi

ARCHIVE="dist/Spritemap_to_Funky-linux-x64.tar.gz"
rm -f "$ARCHIVE"
tar -czf "$ARCHIVE" -C "$STAGE" Spritemap_to_Funky-linux-x64

echo "Release package created: $ARCHIVE"

#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

# Busca un binario ya compilado para usar la UI embebida.
CANDIDATES=(
  "$ROOT/spritemap_funky"
  "$ROOT/target/release/spritemap_funky"
  "$ROOT/target/debug/spritemap_funky"
)
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
  CANDIDATES+=("$CARGO_TARGET_DIR/release/spritemap_funky" "$CARGO_TARGET_DIR/debug/spritemap_funky")
fi
if [[ -n "${PREFIX:-}" && "$PREFIX" == *com.termux* ]]; then
  CANDIDATES+=("$PREFIX/tmp/spritemap-to-funky-target/release/spritemap_funky")
fi

for bin in "${CANDIDATES[@]}"; do
  if [[ -x "$bin" ]]; then
    exec "$bin" ui "$@"
  fi
done

# Sin binario: puente Python (detecta target/release o target/debug).
exec python3 "$ROOT/ui/server.py" "$@"

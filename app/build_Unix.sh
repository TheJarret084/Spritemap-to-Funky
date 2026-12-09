#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

# En Termux el almacenamiento compartido (/storage/...) suele estar montado
# sin permiso de ejecución. Compilamos en $PREFIX/tmp para que el binario
# resultante sí se pueda ejecutar.
if [[ "${PREFIX:-}" == *com.termux* ]]; then
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PREFIX/tmp/spritemap-to-funky-target}"
else
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
fi

cargo build --release

BIN="$CARGO_TARGET_DIR/release/spritemap_funky"
if [[ -f "${BIN}.exe" ]]; then
  BIN="${BIN}.exe"
fi

echo
echo "Binario: $BIN"
echo "UI:      python3 ui/server.py"

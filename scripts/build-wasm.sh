#!/usr/bin/env bash
# Builds the oxglt-wasm crate and regenerates oxglt-wasm/pkg/generated/.
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  echo "error: wasm-bindgen CLI not found (install wasm-bindgen-cli 0.2.130)" >&2
  exit 1
fi

rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true

cargo build -p oxglt-wasm --release --target wasm32-unknown-unknown

mkdir -p oxglt-wasm/pkg/generated
wasm-bindgen \
  --target web \
  --out-dir oxglt-wasm/pkg/generated \
  --out-name oxglt_wasm \
  target/wasm32-unknown-unknown/release/oxglt_wasm.wasm

echo "built oxglt-wasm/pkg/generated/oxglt_wasm_bg.wasm"

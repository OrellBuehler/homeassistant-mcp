#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
export HASS_ENDPOINT_LOG="$PWD/target/api/requests.log"
rm -f "$HASS_ENDPOINT_LOG"
cargo test --quiet
node scripts/ha-api.mjs check
node scripts/api-contract.mjs "$@"

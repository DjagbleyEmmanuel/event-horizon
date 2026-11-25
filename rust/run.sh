#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ ! -x target/release/event-horizon ]]; then
  ./build.sh
fi
exec target/release/event-horizon "$@"

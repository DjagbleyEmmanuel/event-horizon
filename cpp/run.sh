#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ ! -x build/event-horizon ]]; then
  ./build.sh
fi
exec ./build/event-horizon "$@"

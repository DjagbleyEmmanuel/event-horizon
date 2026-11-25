#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ ! -x venv/bin/python ]]; then
  ./build.sh
fi
exec venv/bin/python src/main.py "$@"

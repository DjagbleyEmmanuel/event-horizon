#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
if [[ ! -x venv/bin/python ]]; then
  python3 -m venv venv
fi
./venv/bin/pip install --quiet --retries 10 --timeout 60 -r requirements.txt
cd src
../venv/bin/python -m unittest -v tests

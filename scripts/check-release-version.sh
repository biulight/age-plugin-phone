#!/usr/bin/env bash
set -euo pipefail
[[ $# -le 1 ]] || exit 64

# Use the same Python 3.11+ TOML parser as the crates.io release gates.
python=python3
if ! python3 -B -c 'import tomllib' 2>/dev/null; then
  python=python3.11
fi
exec "$python" -B "$(dirname "$0")/release/candidate.py" "$@"

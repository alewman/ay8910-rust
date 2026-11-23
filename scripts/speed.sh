#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Speed, reported and not a gate: examples/speed.rs, and the same on the reference under PyPy.
# Usage: scripts/speed.sh [seconds for Rust, default 20] [seconds for Python, default 5]
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$ROOT"
nice cargo run --release -q --example speed -- "${1:-20}"
echo "reference (ay8910-python on $("$PYTHON" -c 'import sys; print(sys.implementation.name, sys.version.split()[0])')):"
nice "$PYTHON" -I "$ROOT/scripts/speed_ref.py" "${2:-5}"

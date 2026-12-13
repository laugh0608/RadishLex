#!/usr/bin/env bash
set -euo pipefail
umask 077

script_dir="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
exec python3 -I -B "$script_dir/macos-imk/verify_origin.py" "$@"

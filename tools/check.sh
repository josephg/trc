#!/bin/bash
# tools/check.sh [--pgo] [--leaf] [--only NAME] ..: all tests. What it does and its options: tools/check.py --help
exec python3 "$(dirname "$0")/check.py" "$@"

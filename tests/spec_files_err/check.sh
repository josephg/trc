#!/bin/bash
# check.sh COMPILER [cases..] : see tests/spec_check.py. `check.sh rustc` checks the tests themselves.
d=$(cd "$(dirname "$0")" && pwd); exec python3 "$d/../spec_check.py" "$d" "$@"

#!/bin/bash
# checks.sh [OLD]: all that has to stay right after a step of the tuning, through the queue, at the same time: the judge's 1,123 programs, 12 real
# crates against rustc, groups of bodies of any size give the same, and, if OLD is a commit, whether the libraries of 11 crates are the same as with that one, byte for byte.
cd "$(dirname "$0")/.." || exit 1; Q=/Users/seph/src/derust/queue/bin/q; J=()
job() { local id; id=$("$Q" test --as optimiser --detach "$@" | grep -o '#[0-9]*' | head -1 | tr -d '#'); J+=("$id"); }
job --build iter --cores 8 --name core-price-judge --limit 40m --time 7m -- python3 trial/all.py
job --build iter --cores 6 --name core-price-real --time 1m -- python3 trial/real.py strsim either scopeguard utf8parse itoa smallvec hashbrown itertools bstr regex_automata clap_builder serde_json
job --build iter --cores 1 --name core-price-groups --time 1m -- python3 trial/groups.py either hashbrown itertools clap_builder regex_syntax serde_core bstr serde_json regex_automata smallvec
[ -n "$1" ] && job --build OLD="$1":iter --build NEW=iter --name core-price-same --cores 2 --time 1m -- python3 trial/same.py strsim either hashbrown itertools clap_builder regex_syntax serde_core bstr serde_json regex_automata smallvec
bad=0; for id in "${J[@]}"; do "$Q" wait "$id" > /dev/null || bad=1; "$Q" show "$id" | head -1; "$Q" log "$id" --out | tail -14 | cut -c1-260; done; exit $bad

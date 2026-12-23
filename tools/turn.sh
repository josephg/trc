#!/bin/bash
# tools/turn.sh is ~/src/derust/quiet and ~/src/derust/busy on the machine for checks and timings: see tools/host.sh. Both kinds wait in one line, first come first served:
# each has a ticket in target/queue, TIME.PID; who is first in it takes a place (busy.1 to 3), then the machine, and then leaves the line. Tickets of dead ones are thrown away.
d=${DERUST_LOCKS:-$HOME/src/derust/target}; t=$(date +%s%N).$$; : > "$d/queue/$t"; trap 'rm -f "$d/queue/$t"' EXIT
waits() { local a; mapfile -d '' -t a 2>> /dev/null < "/proc/$1/cmdline"; [[ ${a[0]} == */bash && ( ${a[1]} == *busy || ${a[1]} == *quiet ) ]]; }
first() { local f; for f in $(LC_ALL=C ls "$d/queue"); do [ "$f" != "$t" ] || return 0; if waits "${f#*.}"; then return 1; else rm -f "$d/queue/$f"; fi; done; : > "$d/queue/$t"; return 1; }
until first; do sleep 0.5; done
kind=-x; case $0 in *busy) kind=-s; while :; do for i in 1 2 3; do exec 7>> "$d/busy.$i"; flock -n 7 && break 2; done; sleep 0.5; done;; esac
exec 8>> "$d/gate.lock"; flock 8; exec 9>> "$d/machine.lock"; flock $kind 9; exec 8>&-; rm -f "$d/queue/$t"
"$@" 7>&- 9>&-

#!/bin/bash
# tools/turn.sh is ~/src/derust/quiet and ~/src/derust/busy on the machine for checks and timings: see tools/host.sh. Both kinds wait in one line, first come first served:
# each has a ticket in target/queue, TIME.PID, with a 0 in front for `cargo build`, which others wait for; who is first in it takes a place (busy.1 to 3, or as many as target/places says: more than 3 on the machine for tests, as long as 12 GB of memory are free), then the machine, and then leaves the line. Tickets of dead ones are thrown away. LATER=1 busy CMD: behind all that is not `later` (fuzzers for long runs). FIRST=1 busy CMD: in front of all others, for what lands on main.
# Its own variables are called turn_..: one that the caller has exported would reach CMD changed.
turn_d=${DERUST_LOCKS:-$HOME/src/derust/target}; turn_b=; [ "$1 $2" != "cargo build" ] || turn_b=0; turn_t=${LATER:+z}${FIRST:+00}$turn_b$(date +%s%N).$$; : > "$turn_d/queue/$turn_t"; trap 'rm -f "$turn_d/queue/$turn_t"; [ -z "$turn_s" ] || turn_log "${turn_x:-killed}"' EXIT
# target/queue.log, for tools/queueview.py: a line when CMD starts, and the same with the time and the exit code when it ends (`killed` if this script was killed; no second line after kill -9). Only bash itself, no other program.
turn_s=; turn_x=
turn_log() { { printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$turn_t" "${0##*/}" "$turn_s" "${1:+$EPOCHSECONDS}" "$1" "${TURN_NAME//[$'\t\n']/ }" "${PWD//[$'\t\n']/ }" "${turn_c//[$'\t\n']/ }" >> "$turn_d/queue.log"; } 2>> /dev/null; }
waits() { local a; mapfile -d '' -t a 2>> /dev/null < "/proc/$1/cmdline"; [[ ${a[0]} == */bash && ( ${a[1]} == *busy || ${a[1]} == *quiet ) ]]; }
first() { local f; for f in $(LC_ALL=C ls "$turn_d/queue"); do [ "$f" != "$turn_t" ] || return 0; if waits "${f#*.}"; then return 1; else rm -f "$turn_d/queue/$f"; fi; done; : > "$turn_d/queue/$turn_t"; return 1; }
until first; do sleep 0.5; done
turn_kind=-x; case $0 in *busy) turn_kind=-s; while :; do
  turn_n=$(cat "$turn_d/places" 2>> /dev/null || echo 3)
  if ((turn_n <= 3 || $(awk '/^MemAvailable/ { print int($2 / 1048576) }' /proc/meminfo) >= 12)); then for ((turn_i = 1; turn_i <= turn_n; turn_i++)); do exec 7>> "$turn_d/busy.$turn_i"; flock -n 7 && break 2; done; fi; sleep 0.5; done;; esac
# The second flock does not keep the gate: if the caller is killed it stays behind, and would hold up all others.
# A timing has to wait for what is at work, and nobody else may begin while it does. The first times only for a minute, or a long job
# would leave the machine idle; then it lets the others through and comes back two minutes later. The fourth time it waits until
# it has the machine, however long that takes. There is no limit to how long it runs.
exec 9>> "$turn_d/machine.lock"
if [ $turn_kind = -s ]; then exec 8>> "$turn_d/gate.lock"; flock 8; flock -s 9 8>&-; exec 8>&-
else turn_i=1; until exec 8>> "$turn_d/gate.lock"; flock 8; flock $([ $turn_i -gt 3 ] || echo "-w ${QUIET_WAITS:-60}") -x 9 8>&-; do exec 8>&-; rm -f "$turn_d/queue/$turn_t"; sleep ${QUIET_BACK:-120}; turn_i=$((turn_i + 1)); : > "$turn_d/queue/$turn_t"; until first; do sleep 0.5; done; done; exec 8>&-; fi
rm -f "$turn_d/queue/$turn_t"
# A timing is alone on the machine, so nobody else can write to the log while it is cut.
turn_s=$EPOCHSECONDS; turn_c=$*; turn_c=${turn_c:0:2000}
[ $turn_kind = -s ] || { tail -n 1000 "$turn_d/queue.log" > "$turn_d/queue.log.new" && mv "$turn_d/queue.log.new" "$turn_d/queue.log"; } 2>> /dev/null
turn_log ""
export DERUST_CACHE=${DERUST_CACHE:-$HOME/src/derust/target/std}
# No dumps of programs that crash. Where the system gives dumps to a program (systemd-coredump), a limit of 0 does not prevent them, one of a single byte does;
# the filter makes them nearly empty where a script below sets 0 again.
prlimit --pid $$ --core=1:1
echo 0 > /proc/self/coredump_filter
# A program that runs away must not take the whole machine with it (leaf, 2026-12-25): what is called with `busy` gets 40 % of the memory, all its processes together, and no swap.
# It has a name of its own: the usual one is made from the process id, which CMD keeps, so a `systemd-run` in CMD would fail.
# Not `ulimit -v`: the compiler reserves 32 GB of addresses that it never uses.
# TURN_WEIGHT: its share of the processors when there are too few, 100 for others.
turn_limit=()
[ $turn_kind != -s ] || turn_limit=(systemd-run --user --scope -q --collect --unit="busy-$$-$(date +%s%N)" -p MemoryMax="${TURN_MEMORY:-40%}" -p MemorySwapMax=0 -p CPUWeight="${TURN_WEIGHT:-100}" -p OOMPolicy=continue)
"${turn_limit[@]}" "$@" 7>&- 9>&-
turn_x=$?; exit $turn_x

#!/bin/bash
# tools/queueview.sh: shows the queues of the machines for tests in the browser, all on one page: http://localhost:8123
# Starts tools/queueview.py on each if it does not run, and keeps a tunnel to each open, also over a restart of either side. Again after a restart of this computer.
# RESTART=1: a new version of queueview.py; NO_OPEN=1: no browser. --keep HOST PORT: what stays behind for one machine.
machines="leaf:8123 simbox:8124"
ssh_=(ssh -o ConnectTimeout=5 -o BatchMode=yes)
answers() { curl -sfm 5 -o /dev/null "http://127.0.0.1:$1/state"; }
# Starts the server there, from the copy that lies there. $3: ends the one that runs first.
start() { "${ssh_[@]}" "$1" "cd ~/src/derust/target || exit 1; old=\$(cat queueview.pid 2>> /dev/null)
[ -z '$3' ] || ! grep -qs queueview.py /proc/\$old/cmdline || { kill \$old; sleep 0.5; }
curl -sfm 5 -o /dev/null http://127.0.0.1:$2/state && exit
setsid nohup python3 queueview.py $2 > queueview.log 2>&1 < /dev/null & echo \$! > queueview.pid; sleep 1"; }
if [ "$1" = --keep ]; then
  while :; do start "$2" "$3" 2>> /dev/null && "${ssh_[@]}" -N -o ExitOnForwardFailure=yes -o ServerAliveInterval=15 -L "127.0.0.1:$3:127.0.0.1:$3" "$2" 2>> /dev/null; sleep 20; done
fi
cd "$(dirname "$0")" || exit 1
for m in $machines; do
  host=${m%:*} port=${m#*:}
  if [ -n "$RESTART" ] || ! answers "$port"; then
    "${ssh_[@]}" "$host" "mkdir -p ~/src/derust/target && cd ~/src/derust/target && cat > queueview.new && mv queueview.new queueview.py" < queueview.py && start "$host" "$port" "$RESTART" || echo "$host does not answer; its part of the page fills when it does"
  fi
  # From a copy: the folder of this script may be one that goes away.
  copy=$HOME/Library/Caches/derust-queueview.sh; [ -d "${copy%/*}" ] || copy=/tmp/derust-queueview.sh; cp "$(basename "$0")" "$copy"
  pgrep -qf "derust-queueview.sh --keep $host $port" || nohup bash "$copy" --keep "$host" "$port" > /dev/null 2>&1 &
done
for i in 1 2 3 4 5 6 7 8; do answers 8123 && break; sleep 1; done
echo "http://localhost:8123"
[ -n "$NO_OPEN" ] || open "http://localhost:8123"

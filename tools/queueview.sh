#!/bin/bash
# tools/queueview.sh: shows the queue of the machine for tests in the browser. Starts tools/queueview.py there if it does not run, opens a tunnel to it, prints the address.
# Again after a restart of either machine, or when the page says "No answer". DERUST_HOST=NAME: another machine; QUEUE_PORT=N: another port, if 8123 is taken; RESTART=1: a new version of queueview.py; NO_OPEN=1: no browser.
cd "$(dirname "$0")" || exit 1
host=${DERUST_HOST:-leaf}; port=${QUEUE_PORT:-8123}
answers="curl -sfm 5 -o /dev/null http://127.0.0.1:$port/state"
ssh "$host" "cd ~/src/derust/target || exit 1; cat > queueview.new && mv queueview.new queueview.py
old=\$(cat queueview.pid 2>> /dev/null)
[ -z '$RESTART' ] || ! grep -qs queueview.py /proc/\$old/cmdline || { kill \$old; sleep 0.5; }
$answers && exit
setsid nohup python3 queueview.py $port > queueview.log 2>&1 < /dev/null & echo \$! > queueview.pid; sleep 1; $answers" < queueview.py ||
  { echo "no answer on port $port of $host: see ~/src/derust/target/queueview.log there"; exit 1; }
$answers || ssh -f -N -o ExitOnForwardFailure=yes -o ServerAliveInterval=30 -L "127.0.0.1:$port:127.0.0.1:$port" "$host" > /dev/null 2>&1 ||
  { echo "no tunnel: is port $port taken here? QUEUE_PORT=8124 $0"; exit 1; }
echo "http://localhost:$port"
[ -n "$NO_OPEN" ] || open "http://localhost:$port"

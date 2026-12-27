# mini_all.sh : each planted error is told, and only that, whatever the number of threads; right programs run
cd /scratch/dbdesign/mini; cp ../d-fp ../d-iter
want() { case $1 in e1) echo "E0308 1";; e2) echo "E0382 1";; e4) echo "E0425 1";; e5) echo "E0597 1";; esac; }
for e in e1 e2 e4 e5; do for t in 1 2 3 8 8 8; do o=$(T=$t N=60 bash mini.sh $e 2>&1); a="$(echo "$o" | grep -a -o "^error\[E[0-9]*" | cut -c7- | sort | uniq | tr "\n" " ")$(echo "$o" | grep -a -c "^error\[\|^error: error in")"; [ "$a" = "$(want $e)" ] || echo "BAD $e -j$t: $a"; done; done
for x in "stat|42 51" "gen|9 10" "k1|42" "h2|two" "s4|4"; do for t in 1 2 8; do o=$(T=$t bash mini.sh ${x%%|*} 2>&1 | tail -1); [ "$o" = "${x##*|}" ] || echo "BAD ${x%%|*} -j$t: $o"; done; done; echo "mini done"

f=$1; e=$(sed -n 's/^\/\/ *@\{0,1\} *edition: *//p' $f | grep -oE '20[0-9]+' | head -1); o=$(mktemp); fl="--edition ${e:-2021} $(sed -n 's|^// flags: ||p' $f) -Awarnings"
r=$(timeout 30 $c $fl $f -o $o 2>&1); x=$?; [ $x = 0 ] && echo "ACCEPTED $f"; [ $x -gt 1 ] && echo "CRASH $x $f"; [ $x = 1 ] && case "$r" in *"can't compile this yet"*) echo "GAP $f";; esac; rm -f $o

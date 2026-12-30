f=$1; e=$(sed -n 's/^\/\/ *@\{0,1\} *edition: *//p' $f | grep -oE '20[0-9]+' | head -1); o=$(mktemp); fl="--edition ${e:-2021} $(sed -n '1s/^\/\/ flags: //p' $f) -Awarnings"
if ! r=$(timeout 30 $c $fl $f -o $o 2>&1) && timeout 30 $BASE $fl $f -o $o >/dev/null 2>&1; then echo "== $f"; echo "$r" | grep -E '^error|^ *-->' | grep -v aborting | head -${N:-4}; fi; rm -f $o

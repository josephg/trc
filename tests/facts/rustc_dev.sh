#!/bin/sh
# rustc_dev.sh VERSION TRIPLE : prints the folder with rustc's own libraries, for programs that use rustc as a library. Fetches them if they are not there.
set -e; D=$HOME/src/derust/target/rustc-dev-$1-$2
if [ ! -d "$D" ]; then
    mkdir -p "$D.$$"; curl -sSf "https://static.rust-lang.org/dist/rustc-dev-$1-$2.tar.xz" > "$D.$$.tar.xz"
    tar xJf "$D.$$.tar.xz" -C "$D.$$" --strip-components 1; rm "$D.$$.tar.xz"
    mv -T "$D.$$" "$D" 2>/dev/null || [ -d "$D" ]
fi
echo "$D/rustc-dev/lib/rustlib/$2/lib"

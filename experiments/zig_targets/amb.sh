cd ~/src/derust/target/zig-targets
bash ext.sh nm ~/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/lib/rustlib "x86_64-unknown-linux-gnu x86_64-unknown-linux-musl"
tr '\n' ' ' < ext_x86_64-unknown-linux-gnu; echo; echo AMBIGUOUS
nm -D --defined-only /lib/x86_64-linux-gnu/libc.so.6 | awk '{print $3}' | sed 's/@.*//' | sort | uniq -d > dups; comm -12 dups ext_x86_64-unknown-linux-gnu | tr '\n' ' '

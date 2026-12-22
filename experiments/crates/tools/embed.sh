O=$(python3 -c "
b=open('derust-embed','rb').read(); import re
print([m.start() for m in re.finditer(re.escape((0x3130676d69747364 ).to_bytes(8,'little')),b) if m.start()%4096==0][0])"); echo offset $O $((O % 16384))
$1 python3 stat2.py - 30 "./derust-plain|e.rs" "./derust-embed|e.rs" "./derust-plain|e.rs:$2" "./derust-embed|e.rs:./derust-embed@$O" "./derust-plain|u4.rs:$2" "./derust-embed|u4.rs:./derust-embed@$O" | sed -E 's/read.*(total [0-9.]+ wall)/\1/'

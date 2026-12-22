NM=$1; R=$2; S=$3
f() { all=$(ls $R/$1/lib/lib*.rlib | grep -v "libtest\|proc_macro\|getopts\|sysroot\|profiler\|_abort"); $NM --defined-only $all 2>/dev/null | awk 'NF>=3{print $3}' | sort -u > def; $NM -u $all 2>/dev/null | awk 'NF==2{print $2}' | sort -u > und; comm -23 und def > ext_$1; wc -l ext_$1; }
for t in $S; do f $t; done

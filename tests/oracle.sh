# tests/oracle.sh: read by other scripts. `checks OPTIONS`: options for rustc, so that its program has the checks that ours, compiled with OPTIONS, has:
# all of them, but with -O only those that OPTIONS ask for. rustc need not optimise for that.
checks() { local c=on a= o= x; set -- $*; while [ $# -gt 0 ]; do x=$1; [ "$x" != -C ] || { shift; x=-C$1; }; case $x in -O|-Copt-level=[123sz]) c=off;; -Copt-level=0) c=on;; -Cdebug-assertions*) a="-C ${x#-C}";; -Coverflow-checks*) o="-C ${x#-C}";; esac; shift; done
  echo "${a:--C debug-assertions=$c}" $o; }

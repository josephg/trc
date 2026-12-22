#!/bin/bash
# ablation.sh ladder|without [run.py options] : what LLVM's passes are worth for these programs. MIR optimisations are off, overflow checks on,
# one codegen unit; instruction selection and register allocation are always those of -O2.
# ladder: no passes, then more and more of them. without: all of -O2 but one kind of pass.
export RUSTC_BOOTSTRAP=1; w=$1; shift
B='-Copt-level=2 -Coverflow-checks=on -Ccodegen-units=1 -Zinline-mir=no -Zmir-opt-level=0'
N="$B -Cno-prepopulate-passes"; I='cgscc(inline,function(sroa,early-cse,simplifycfg))'
off() { echo "+X:$B -Cllvm-args=-opt-disable=$2=$1"; }
case $w in
ladder) v=("+X:$N=none" "+X:$N '-Cpasses=function(sroa)'=sroa" "+X:$N '-Cpasses=cgscc(inline) function(simplifycfg)'=inline" "+X:$N '-Cpasses=$I'=inl+sroa"
  "+X:$N '-Cpasses=$I function(jump-threading,simplifycfg)'=+thread" "+X:$N '-Cpasses=$I function(jump-threading,instcombine<no-verify-fixpoint>,simplifycfg,early-cse,instcombine<no-verify-fixpoint>)'=+combine"
  "+X:$N '-Cpasses=$I function(jump-threading,instcombine<no-verify-fixpoint>,simplifycfg,gvn,instcombine<no-verify-fixpoint>,simplifycfg)'=+gvn"
  "+X:$N '-Cpasses=$I function(jump-threading,instcombine<no-verify-fixpoint>,simplifycfg,gvn,instcombine<no-verify-fixpoint>,simplifycfg,loop-simplify,lcssa,loop-mssa(loop-rotate,licm),instcombine<no-verify-fixpoint>,simplifycfg)'=+licm");;
without) v=("$(off inline inline)" "$(off sroa sroa)" "$(off instcombine instcombine)" "$(off cse early-cse,gvn,newgvn)" "$(off licm licm)" "$(off thread jump-threading,correlated-propagation)" "$(off unroll loop-unroll,loop-unroll-full)" "$(off vector loop-vectorize,slp-vectorizer)" "$(off simplify simplifycfg)" "$(off indvars indvars,loop-reduce)");;
esac
exec python3 "$(dirname "$0")/run.py" "$@" "${v[@]}" "+X:$B=O2c"

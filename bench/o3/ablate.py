#!/usr/bin/env python3
"""What is each part of LLVM worth for these programs? Prints the labels for suite.py: all of -O3, but one part left out.

    suite.py build OUT -k 4 $(ablate.py)      then `time` and `report -b all`
"""
B = "rustc,+nightly,-Ccodegen-units=1,-Copt-level=3"
PASSES = {
    "inline": "inline", "sroa": "sroa", "combine": "instcombine,aggressive-instcombine", "gvn": "gvn,newgvn,early-cse",
    "licm": "licm", "thread": "jump-threading,correlated-propagation", "unroll": "loop-unroll,loop-unroll-full",
    "indvars": "indvars", "simplifycfg": "simplifycfg", "sccp": "sccp,ipsccp", "dse": "dse,memcpyopt", "rotate": "loop-rotate",
    "vector": "loop-vectorize,slp-vectorizer", "vecloop": "loop-vectorize", "vecslp": "slp-vectorizer",
    "unswitch": "simple-loop-unswitch", "idiom": "loop-idiom", "reassoc": "reassociate",
    "fnattrs": "function-attrs,rpo-function-attrs,argpromotion,deadargelim",
}
FLAGS = {
    "ra-basic": "-Cllvm-args=-optimize-regalloc=true -regalloc=basic",
    "sched": "-Cllvm-args=-enable-misched=false -enable-post-misched=false", "lsr": "-Cllvm-args=-disable-lsr",
    "noalias": "-Cllvm-args=-enable-scoped-noalias=false -enable-noalias-to-md-conversion=false", "mir": "-Zmir-opt-level=0", "mlicm": "-Cllvm-args=-disable-machine-licm -disable-machine-cse",
    "blockplace": "-Cllvm-args=-disable-block-placement",
}


def labels():
    yield f"all={B}"
    for name, passes in PASSES.items():
        yield f"{name}={B},-Cllvm-args=" + "-opt-disable=" + passes.replace(",", ":")
    for name, flag in FLAGS.items():
        yield f"{name}={B},{flag.replace(' ', '+')}"


if __name__ == "__main__":
    print("\n".join(labels()))

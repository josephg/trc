#!/bin/sh
# dump.sh std | crates: writes the bodies of core, alloc and std, or of the 11 crates, and what rustc says of them, into kept/bodies/std
# or kept/bodies/crates. Both make the data `bodies` anew:
#   q test --cores 6 --data bodies --keep bodies=kept/bodies -- 'core/body/lab/dump.sh std && core/body/lab/dump.sh crates'
# In `crates` are also those of `crates/src`, for what the 11 have too little of. Prints how many bodies were left out, and why.
# These data differ from those of the lab in two things that the lab's driver told wrong:
# a trait that is in scope twice stands once in a list, and `super` in a path has a meaning.
set -e; cd "$(dirname "$0")"; HERE=$PWD; V=1.101.0; TRIPLE=x86_64-unknown-linux-gnu
KEPT=$(cd ../../.. && pwd)/kept; OUT=$KEPT/bodies; O=$OUT/$1/out; X=$KEPT/work-$1; mkdir -p "$O" "$X"
[ -d "$OUT/lab" ] || { cp -r "${DATA:?it needs q test --data bodies}/bodies/lab" "$OUT/lab"; chmod -R u+w "$OUT/lab"; }  # what the lab said, for judge.py
DEV=$(./rustc_dev.sh $V $TRIPLE); LIB=$(rustc +$V --print sysroot)/lib
RUSTC_BOOTSTRAP=1 rustc +$V --edition 2024 --cap-lints=allow -Copt-level=1 dump/main.rs -o "$KEPT/dump" -L "$DEV" -Clink-arg=-L"$LIB" -Clink-arg=-Wl,-rpath,"$LIB"
rm -f "$O"/*
export LAB_OUT="$O" CARGO_TARGET_DIR="$X/target" RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Zalways-encode-mir
rm -rf "$X/target"
case $1 in
std)
    mkdir -p "$X/project/src"; echo '#![no_std]' > "$X/project/src/lib.rs"
    printf '[package]\nname = "nothing"\nversion = "0.0.0"\nedition = "2024"\n[workspace]\n' > "$X/project/Cargo.toml"
    export LAB_MEND="$HERE/std_mend.py" LAB_CRATES=core,alloc,std LAB_DUMP="$KEPT/dump" RUSTC_WRAPPER="$HERE/std_wrap.py"
    cd "$X/project"; cargo +$V check --lib --keep-going -Zbuild-std=core,alloc,std --target $TRIPLE 2>&1 | tail -3
    # The world of a crate names three types of alloc. In core they are nowhere, so names without a type will do.
    for n in 1:alloc::boxed::Box 2:alloc::vec::Vec 3:alloc::string::String; do echo "D 9000000${n%%:*} fffffffffffffffe000000000000000${n%%:*} ${n#*:}"; done >> "$O/core@0.0.0+own.world";;
crates)
    export LAB_MEND="$HERE/crates_mend.py" RUSTC_WRAPPER="$KEPT/dump"
    export LAB_CRATES=all,bstr,clap_builder,hashbrown@0.17.2,itertools@0.15.0,rayon,regex_automata,serde_core,serde_json,syn@3.0.12,time,tokio
    export LAB_FEATURES=prelude_import,fmt_internals,fmt_helpers_for_derive,stmt_expr_attributes,thread_local,libstd_sys_internals,rt,forced_keywords,panic_internals,derive_eq_internals,structural_match,core_intrinsics,derive_clone_copy_internals,print_internals,hint_must_use,liballoc_internals,rustc_attrs,coverage_attribute,thread_local_internals,panic_unwind,unsafe_binders,trivial_clone,format_args_nl,derive_const,const_trait_impl,allow_internal_unsafe,allow_internal_unstable
    mkdir -p "$X/project"; cp -r crates/. "$X/project"; cd "$X/project"; cargo +$V check --lib --keep-going 2>&1 | tail -3;;
esac
grep -H '^error' "$O"/*.err | head -20 || true
head -40 "$O"/*.counts

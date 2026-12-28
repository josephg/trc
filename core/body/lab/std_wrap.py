#!/usr/bin/env python3
"""As RUSTC_WRAPPER: compiles as asked, then calls the lab's driver as if the crate were only to be checked, which is what it looks at."""
import os, subprocess, sys
args = sys.argv[1:]
done = subprocess.run(args)
if done.returncode or "--crate-name" not in args or "build_script_build" in args or "___" in args:
    sys.exit(done.returncode)
aside = os.environ["LAB_OUT"] + "/../aside"
os.makedirs(aside, exist_ok=True)
args = [("--emit=dep-info,metadata" if a.startswith("--emit") else a) for a in args]
args[args.index("--out-dir") + 1] = aside
args = [a for a in args if not a.startswith("--json") and not a.startswith("--error-format")]
# Unstable parts that the expanded text names; a crate knows only some of them, and refuses the others.
common = "prelude_import fmt_internals fmt_helpers_for_derive stmt_expr_attributes forced_keywords panic_internals derive_eq_internals structural_match core_intrinsics derive_clone_copy_internals hint_must_use rustc_attrs coverage_attribute unsafe_binders trivial_clone format_args_nl derive_const const_trait_impl allow_internal_unsafe allow_internal_unstable super_let"
own = {"alloc": "liballoc_internals", "std": "liballoc_internals thread_local libstd_sys_internals rt print_internals thread_local_internals panic_unwind io_const_error_internals pin_macro_internals"}
name = args[args.index("--crate-name") + 1]
env = dict(os.environ, LAB_FEATURES=",".join((common + " " + own.get(name, "")).split()))
env.pop("CARGO_MAKEFLAGS", None)
told = subprocess.run([os.environ["LAB_DUMP"]] + args, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
with open(f"{os.environ['LAB_OUT']}/{name}.log", "w") as log:
    log.write(told.stdout)

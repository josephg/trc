#!/usr/bin/env python3
"""tests/stable.py COMPILER [--no-rustc]: unstable features and `-Z` are refused unless RUSTC_BOOTSTRAP allows them.

Each case is given to a stable rustc too, which must say the same."""

import os
import subprocess
import sys
import tempfile
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../tools'))
import rustversion  # rustc of the version that we follow

FEATURE = "`#![feature]` may not be used on the stable release channel"
OPTION = "the option `Z` is only accepted on the nightly compiler"
PLAIN = "fn main() {}"
UNSTABLE = "#![feature(rustc_attrs)]\nfn main() {}"

# (RUSTC_BOOTSTRAP or None, options, program, what the error says or None, its line and column)
CASES = [
    (None, "", UNSTABLE, FEATURE, "1:1"),
    ("0", "", UNSTABLE, FEATURE, "1:1"),
    ("-1", "", UNSTABLE, FEATURE, "1:1"),
    ("1", "", UNSTABLE, None, None),
    ("a", "", UNSTABLE, FEATURE, "1:1"),
    ("a", "--crate-name a", UNSTABLE, None, None),
    ("b,a", "--crate-name a", UNSTABLE, None, None),
    ("b", "--crate-name a", UNSTABLE, FEATURE, "1:1"),
    # Only the option counts, not the attribute.
    ("a", "", '#![crate_name = "a"]\n' + UNSTABLE, FEATURE, "2:1"),
    # Also one that everybody may use by now, but not an empty list, nor what is not at the start of the crate.
    (None, "", "#![feature(let_chains)]\nfn main() {}", FEATURE, "1:1"),
    (None, "", "#![feature()]\nfn main() {}", None, None),
    (None, "", "mod m { #![feature(rustc_attrs)] }\nfn main() {}", None, None),
    (None, "", "#![cfg_attr(all(), feature(rustc_attrs))]\nfn main() {}", FEATURE, "1:20"),
    (None, "", "#![cfg_attr(any(), feature(rustc_attrs))]\nfn main() {}", None, None),
    # As build scripts ask, whose lints are off.
    (None, "--cap-lints allow --crate-type lib --emit metadata", "#![feature(rustc_attrs)]", FEATURE, "1:1"),
    (None, "-Z unstable-options", PLAIN, OPTION, None),
    ("1", "-Z unstable-options", PLAIN, None, None),
]


def compile_with(compiler, case, folder):
    """The first error with its place, or None."""
    allowed, options, program, _, _ = case
    environment = {name: value for name, value in os.environ.items() if name != "RUSTC_BOOTSTRAP"}
    if allowed is not None:
        environment["RUSTC_BOOTSTRAP"] = allowed
    source = os.path.join(folder, "x.rs")
    with open(source, "w") as file:
        file.write(program + "\n")
    command = [compiler, "--edition", "2021", *options.split(), source, "-o", os.path.join(folder, "x")]
    done = subprocess.run(command, env=environment, capture_output=True, text=True, timeout=60)
    if done.returncode == 0:
        return None
    return done.stderr


def right(said, case):
    """Is that what the case wants?"""
    _, _, _, message, place = case
    if said is None or message is None:
        return said is None and message is None
    return message in said and (place is None or f"x.rs:{place}\n" in said)


def main():
    compilers = [os.path.abspath(sys.argv[1])]
    if "--no-rustc" not in sys.argv:
        compilers.append("rustc")
    bad = 0
    with tempfile.TemporaryDirectory() as folder:
        for case in CASES:
            for compiler in compilers:
                said = compile_with(compiler, case, folder)
                if not right(said, case):
                    bad += 1
                    print(f"FAIL {compiler}: {case}\n  says {said}")
    print(f"stable: {len(CASES)} cases, {bad} bad")
    return bad != 0


if __name__ == "__main__":
    sys.exit(main())

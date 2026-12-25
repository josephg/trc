#!/usr/bin/env python3
"""names.py COMPILER : which files are written if no name is given, or one for several kinds of output. As with rustc, which runs beside it."""
import os
import subprocess
import sys
import tempfile
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../tools'))
import rustversion  # rustc of the version that we follow

SOURCES = {
    "a-b.rs": "fn main() {}",
    "a.b.rs": "fn main() {}",
    "named.rs": '#![crate_name = "other"]\nfn main() {}',
    "lib-x.rs": "pub fn f() {}",
    "says.rs": '#![crate_type = "lib"]\npub fn f() {}',
    "macros.rs": "extern crate proc_macro;",
    "plain": "fn main() {}",
}
OUTPUTS = [
    "",
    "--emit metadata",
    "--emit dep-info",
    "--emit link,metadata,dep-info",
    "--emit dep-info=here,link",
    "--emit link=here,dep-info",
    "--emit metadata -o one",
    "--emit dep-info -o one",
    "--emit link,metadata,dep-info -o some.exe",
    "--emit link,metadata -o new-dir.d/some-lib.exe",
    "-o one.exe",
    "-o one.exe --out-dir new-dir.d",
    "--out-dir new-dir.d",
    "--out-dir new-dir.d --emit link,metadata,dep-info",
    "--out-dir new-dir.d --emit dep-info",
    "-C extra-filename=-12",
    "-C extra-filename=-12 -o one",
    "-C extra-filename=-1.2 --emit link,metadata,dep-info",
    "--crate-name given",
    "--crate-name given -C extra-filename=-12 --out-dir new-dir.d --emit link,metadata,dep-info",
    "--test",
    "--print crate-name --print file-names",
    "--print file-names -C extra-filename=-12",
    "--print file-names -o one.exe",
]
KINDS = [
    ("a-b.rs", ""),
    ("a.b.rs", ""),
    ("a.b.rs", "--crate-name x"),
    ("named.rs", ""),
    ("plain", ""),
    ("lib-x.rs", "--crate-type lib"),
    ("lib-x.rs", "--crate-type rlib"),
    ("says.rs", ""),
    ("macros.rs", "--crate-type proc-macro"),
    ("a-b.rs", "--target wasm32-wasip1"),
    ("lib-x.rs", "--target wasm32-unknown-unknown --crate-type cdylib"),
    ("lib-x.rs", "--target wasm32-unknown-unknown --crate-type lib"),
]


def files(directory):
    found = []
    for parent, _, names in os.walk(directory):
        found += [os.path.relpath(os.path.join(parent, name), directory) for name in names]
    return sorted(found)


def result(compiler, arguments, occupied=None):
    """Exit status, what was printed, the first line of each warning, the files."""
    with tempfile.TemporaryDirectory() as directory:
        for name, text in SOURCES.items():
            with open(f"{directory}/{name}", "w") as f:
                f.write(text + "\n")
        # The directory is there in both cases: rustc does not make one for `-o`.
        if "-o new-dir.d/" in " ".join(arguments):
            os.mkdir(f"{directory}/new-dir.d")
        if occupied:
            os.mkdir(f"{directory}/{occupied}")
        done = subprocess.run([compiler, *arguments], cwd=directory, capture_output=True, text=True, timeout=120)
        said = [line for line in done.stderr.splitlines() if line.startswith("warning: ") and not line.endswith("emitted")]
        errors = [line for line in done.stderr.splitlines() if line.startswith("error") and "aborting" not in line]
        return done.returncode, done.stdout, said, errors[:1], [name for name in files(directory) if name not in SOURCES]


def main():
    compiler = os.path.abspath(sys.argv[1])
    cases = []
    for source, kind in KINDS:
        for output in OUTPUTS:
            # A crate has one name.
            if "--crate-name" in kind and "--crate-name" in output or source == "named.rs" and "--crate-name" in output:
                continue
            cases.append(([source, *kind.split(), *output.split()], None))
    cases.append((["a-b.rs"], "a-b"))
    cases.append((["a-b.rs", "-o", "a-b.rs"], None))
    bad = 0
    for arguments, occupied in cases:
        want, got = result("rustc", arguments, occupied), result(compiler, arguments, occupied)
        if want != got:
            bad += 1
            print(f"FAIL {' '.join(arguments)}\n  rustc:  {want}\n  derust: {got}")
    print(f"names of files: {len(cases)} command lines, {bad} bad")
    return bad != 0


sys.exit(main())

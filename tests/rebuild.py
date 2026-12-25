#!/usr/bin/env python3
"""Does a build after an edit give what a clean build gives? Random edits in workspaces of cargo.

    tests/rebuild.py DERUST [-n EDITS] [-s SEED] [--trees N] [--tree FOLDER] [-v] [--keep]

Without --tree it makes N workspaces of its own (SEED, SEED + 1, ..): crates that need each other at random, crates of others below
them (a vendored source, which cargo treats as crates.io), a crate of macros and a build script. With it, a copy of that folder is used.

After each edit cargo runs in the folder that saw all edits before, as `build`, `check`, `check` then `build` and so on, and then in an
empty folder. Both must say the same, and the programs must be the same bytes. The empty folder has the same path, as the other is moved
away meanwhile: so nothing may differ. Numbers of threads are chosen anew for each run, so they may change nothing either.
An edit that is an error is taken back in the next step, which is a test of its own.
"""
import argparse
import hashlib
import json
import os
import pathlib
import random
import re
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "tools"))
import rustversion

SECONDS = 120
RUNS = [["build"], ["build"], ["check"], ["check", "build"], ["build", "check"], ["test"], ["check", "test", "build"]]
# After an error the rest is compiled too, so that all errors are seen in every order. `cargo test` cannot do that; this makes the same programs.
COMMANDS = {"build": ["build", "--keep-going"], "check": ["check", "--keep-going"], "test": ["build", "--tests", "--keep-going"]}
INTEGERS = ["u16", "u32", "u64", "i64", "usize"]

# ---- workspaces of our own ----

CRATE = """//! Crate NAME.
pub mod part;
USES
#[derive(Clone, Default, Debug)]
pub struct Data_NAME {
    pub a: u32,
    pub list: Vec<u64>,
}
impl Data_NAME {
    pub fn total(&self) -> u64 {
        let k = 3;
        self.list.iter().sum::<u64>() + self.a as u64 + k
    }
}
pub trait Named_NAME {
    fn name(&self) -> String {
        format!("NAME {}", 1)
    }
}
impl<T: std::fmt::Debug> Named_NAME for T {}
pub const SIZE: usize = 4;
pub static TABLE: [u32; SIZE] = [7; SIZE];
pub fn plain(x: u32) -> u64 {
    let k = 5;
    (x as u64).wrapping_mul(k) + part::inner(2 as _) + TABLE.len() as u64 CALLS
}
#[inline]
pub fn small(x: u32) -> u64 {
    x as u64 + 9
}
pub fn generic<T: Clone + std::fmt::Debug>(x: &T) -> (T, String) {
    let k = 11;
    (x.clone(), format!("{:?} {}", x, k))
}
#[macro_export]
macro_rules! make_NAME {
    ($x:expr) => {
        $crate::plain($x as _) + 13
    };
}
#[cfg(test)]
mod tests {
    #[test]
    fn it_runs() {
        assert!(super::plain(1 as _) > 0);
    }
}
"""
PART = """pub fn inner(x: u32) -> u64 {
    let k = 17;
    let f = |y: u64| y + k;
    f(x as u64)
}
"""
MAIN = """USES
fn main() {
    let mut sum = 19;
    sum += 0 CALLS;
    println!("{sum}");
}
"""
MACROS = """use proc_macro::TokenStream;
#[proc_macro]
pub fn seven(_: TokenStream) -> TokenStream {
    let k = 7;
    format!("{k}u64").parse().unwrap()
}
"""
BUILD_SCRIPT = """fn main() {
    let k = 23;
    let to = std::env::var("OUT_DIR").unwrap() + "/made.rs";
    std::fs::write(to, format!("pub const MADE: u64 = {k};")).unwrap();
    println!("cargo:rerun-if-changed=build.rs");
}
"""


def calls(names):
    """Something of each crate of `names`, as a sum."""
    def one(n):
        return (f"+ {n}::plain(1 as _) + {n}::small(2 as _) + {n}::make_{n}!(3) + {n}::generic(&vec![1u8]).1.len() as u64"
                f" + {n}::Data_{n} {{ a: 4, ..Default::default() }}.total() + {{ use {n}::Named_{n} as _; {n}::Named_{n}::name(&1).len() as u64 }}")
    return " ".join(one(n) for n in names)


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def manifest(name, needs, more=""):
    lines = "".join(f"{n} = {how}\n" for n, how in needs)
    return f'[package]\nname = "{name}"\nversion = "1.0.0"\nedition = "2021"\n{more}\n[dependencies]\n{lines}'


def library(folder, name, needs):
    """A crate that uses those of `needs`, pairs of a name and what stands in Cargo.toml."""
    write(folder / "Cargo.toml", manifest(name, needs))
    text = CRATE.replace("USES", "").replace("CALLS", calls(n for n, _ in needs)).replace("NAME", name)
    write(folder / "src/lib.rs", "#![allow(non_camel_case_types, non_snake_case, unused)]\n" + text)
    write(folder / "src/part.rs", PART)


def some(rng, names, how):
    names = list(names)
    return [(n, how(n)) for n in sorted(rng.sample(names, rng.randint(0, min(3, len(names)))))]


def make_tree(root, rng):
    """A workspace with crates of others (`far`), its own (`near`) and programs."""
    far = [f"far{i}" for i in range(rng.randint(3, 7))]
    near = [f"near{i}" for i in range(rng.randint(2, 6))]
    version, path = (lambda n: '"1.0.0"'), (lambda n: f'{{ path = "../{n}" }}')
    make_vendor(root, {name: some(rng, far[:i], version) for i, name in enumerate(far)})
    for i, name in enumerate(near):
        library(root / name, name, some(rng, far, version) + some(rng, near[:i], path))
    write(root / "macros/Cargo.toml", manifest("macros", [], "[lib]\nproc-macro = true\n"))
    write(root / "macros/src/lib.rs", MACROS)
    programs = [f"app{i}" for i in range(rng.randint(1, 2))]
    for name in programs:
        needs = some(rng, far, version) + [(n, path(n)) for n in sorted(rng.sample(near, rng.randint(1, len(near))))]
        write(root / name / "Cargo.toml", manifest(name, needs + [("macros", path("macros"))]))
        text = MAIN.replace("CALLS", calls(n for n, _ in needs) + " + macros::seven!() + MADE")
        write(root / name / "src/main.rs", text.replace("USES", 'include!(concat!(env!("OUT_DIR"), "/made.rs"));'))
        write(root / name / "build.rs", BUILD_SCRIPT)
    write_workspace(root, near + ["macros"] + programs)


def make_vendor(root, crates):
    """The crates of others, with what each needs, where cargo finds them in place of crates.io."""
    for name, needs in crates.items():
        library(root / "vendor" / name, name, needs)
        write(root / "vendor" / name / ".cargo-checksum.json", '{"files":{}}')
    write(root / ".cargo/config.toml", '[source.crates-io]\nreplace-with = "vendored"\n[source.vendored]\ndirectory = "vendor"\n')


def write_workspace(root, names):
    members = ", ".join(f'"{n}"' for n in names)
    write(root / "Cargo.toml", f'[workspace]\nresolver = "2"\nmembers = [{members}]\nexclude = ["vendor"]\n')


# ---- edits: each takes the text of a file and gives another, or None if there is no place for it ----


def replace_one(rng, pattern, text, change):
    """`change` for one of the places that match `pattern`."""
    places = list(re.finditer(pattern, text, re.M))
    if not places:
        return None
    m = rng.choice(places)
    return text[: m.start()] + change(m) + text[m.end():]


def comment(rng, text):
    lines = text.split("\n")
    places = [i for i, l in enumerate(lines) if re.match(r"(pub |fn |struct |impl|#\[)", l) and not (i and lines[i - 1].endswith("\\"))]
    if not places:
        return None
    lines.insert(rng.choice(places), "// " + "word " * rng.randint(1, 20))
    return "\n".join(lines)


def body(rng, text):
    return replace_one(rng, r"^(\s+(?:let k = |x as u64 \+ ))(\d+)", text, lambda m: m[1] + str(rng.randint(1, 99))) or number(rng, text)


def number(rng, text):
    return replace_one(rng, r"^(\s+let [^\n=]*= )(\d+)\b", text, lambda m: m[1] + str(rng.randint(0, 99)))


def new_function(rng, text):
    name = f"added_{rng.randrange(10**6)}"
    return text + f"\npub fn {name}(x: u64) -> u64 {{\n    let k = {rng.randint(1, 99)};\n    x + k\n}}\n"


def new_field(rng, text):
    kind = rng.choice(["u8", "u64", "String", "Option<Box<u32>>"])
    return replace_one(rng, r"^pub struct \w+ \{\n", text, lambda m: f"{m[0]}    pub added_{rng.randrange(10**6)}: {kind},\n")


def signature(rng, text):
    kinds = "|".join(INTEGERS)
    return replace_one(rng, rf"^(pub fn \w+\(\w+: )({kinds})\b", text, lambda m: m[1] + rng.choice([k for k in INTEGERS if k != m[2]]))


def constant(rng, text):
    return replace_one(rng, r"^(pub const \w+: \w+ = )\d+", text, lambda m: m[1] + str(rng.randint(1, 9)))


def mistake(rng, text):
    wrong = rng.choice(['pub fn wrong() -> u32 { "text" }', "pub fn wrong(x: String) -> String { drop(x); x }", "pub fn wrong( {"])
    return text + "\n" + wrong + "\n"


EDITS = [comment, comment, body, body, body, new_function, new_function, new_field, new_field, signature, signature, constant, mistake]


class Tree:
    def __init__(self, root, rng):
        self.root, self.rng, self.undo = root, rng, None

    def sources(self):
        return sorted(p for p in self.root.rglob("*.rs") if not {"vendor", "target"} & set(p.relative_to(self.root).parts))

    def edit(self, failed):
        """Changes one file, and says how. What failed is taken back, and now and then what did not."""
        if self.undo and (failed or self.rng.random() < 0.1):
            path, text = self.undo
            self.undo = None
            path.write_text(text)
            return f"undo in {path.relative_to(self.root)}"
        while True:
            path, how = self.rng.choice(self.sources()), self.rng.choice(EDITS)
            old = path.read_text()
            new = how(self.rng, old)
            if new and new != old:
                self.undo = (path, old)
                path.write_text(new)
                return f"{how.__name__} in {path.relative_to(self.root)}"


# ---- cargo ----


class Builder:
    """Runs cargo for a tree. `state` has all that a build leaves: the target folder and the temporary files."""

    def __init__(self, compiler, tree, place, rng):
        self.tree, self.rng, self.state, self.aside = tree, rng, place / "state", place / "aside"
        self.wrapper = place / "threads.sh"
        write(self.wrapper, '#!/bin/sh\ncase " $* " in *" --crate-name "*) exec "$@" -j "$THREADS";; *) exec "$@";; esac\n')
        self.wrapper.chmod(0o755)
        self.environment = dict(os.environ, RUSTC=compiler, RUSTC_WRAPPER=str(self.wrapper), CARGO_TARGET_DIR=str(self.state / "target"),
                                TMPDIR=str(self.state / "tmp"), CARGO_NET_OFFLINE="true", CARGO_TERM_COLOR="never", RUSTFLAGS="", CARGO_INCREMENTAL="0")
        for name in ["RUSTC_BOOTSTRAP", "RUSTC_WORKSPACE_WRAPPER"]:
            self.environment.pop(name, None)

    def cargo(self, command):
        """(whether it went well, what the compiler said, the sum of each program)."""
        (self.state / "tmp").mkdir(parents=True, exist_ok=True)
        threads = {"CARGO_BUILD_JOBS": str(self.rng.choice([1, 2, 6])), "THREADS": str(self.rng.choice([1, 2, 8]))}
        done = subprocess.run(["cargo", *COMMANDS[command], "--workspace", "--message-format=json"], cwd=self.tree.root, timeout=SECONDS,
                              env=dict(self.environment, **threads), stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        said, programs = set(), {}
        for line in done.stdout.splitlines():
            if not line.startswith("{"):
                continue
            message = json.loads(line)
            if message["reason"] == "compiler-message":
                said.add(message["message"]["rendered"])
            elif message.get("executable"):
                path = pathlib.Path(message["executable"])
                programs[f"{message['target']['name']} {path.name}"] = hashlib.sha256(path.read_bytes()).hexdigest()
        if done.returncode != 0 and not any(s.startswith("error") for s in said):
            said.add(done.stderr[-3000:])
        return done.returncode == 0, said, programs

    def clean(self, command):
        """The same in an empty folder of the same name."""
        self.state.rename(self.aside)
        try:
            return self.cargo(command)
        finally:
            if self.state.exists():
                shutil.rmtree(self.state)
            self.aside.rename(self.state)


def difference(after, clean):
    """What differs, as a text, or None."""
    if after[0] != clean[0]:
        good, bad = ("clean build", after) if clean[0] else ("build after the edit", clean)
        return f"only the {good} succeeds; the other says\n" + "\n".join(sorted(bad[1]))[:2000]
    if after[1] != clean[1]:
        return "different messages:\n" + "\n--\n".join(sorted(after[1] ^ clean[1]))[:2000]
    if after[2] != clean[2]:
        return "different programs: " + ", ".join(sorted(k for k in after[2].keys() | clean[2].keys() if after[2].get(k) != clean[2].get(k)))
    return None


def joined(state):
    """The images of joined crates and when they were made."""
    return {p: p.stat().st_mtime_ns for p in state.rglob("derust-set-*.img")}


def order(compiler, place):
    """After the second edit in a library of the workspace only that one may be joined again, not the crates of others that it does not need: from the first
    one on they lie below it. What is wrong, or None."""
    root, rng = place / "ws", random.Random(0)
    far = [f"far{i}" for i in range(8)]
    make_vendor(root, {n: [] for n in far})
    library(root / "near", "near", [(far[0], '"1.0.0"')])
    write(root / "app/Cargo.toml", manifest("app", [(n, '"1.0.0"') for n in far] + [("near", '{ path = "../near" }')]))
    write(root / "app/src/main.rs", MAIN.replace("USES", "").replace("CALLS", calls(far + ["near"])))
    write_workspace(root, ["near", "app"])
    builder = Builder(compiler, Tree(root, rng), place, rng)
    first = builder.cargo("build")
    path = root / "near/src/part.rs"
    path.write_text(body(rng, path.read_text()))
    builder.cargo("build")
    before = joined(builder.state)
    path.write_text(new_function(rng, path.read_text()))
    second = builder.cargo("build")
    if not (first[0] and second[0]):
        return "the workspace for the order does not compile\n" + "\n".join(first[1] | second[1])[:2000]
    again = [p.name for p, t in joined(builder.state).items() if before.get(p) != t]
    if not before or len(again) > 1:
        return f"after the second edit in one library {len(again)} crates are joined again, and {len(before)} were before"
    return None


def order_behind(compiler, place):
    """The same where one of others is joined first, which always fits, then the edited one, then more: they come in the order of their names, on `a1`, which has the longest row."""
    root, rng = place / "ws", random.Random(0)
    far = ["a0", "a1", "a2"] + [f"z{i}" for i in range(6)]
    make_vendor(root, {n: [("a0", '"1.0.0"')] if n == "a1" else [] for n in far})
    library(root / "low", "low", [])
    library(root / "high", "high", [(n, '"1.0.0"') for n in far] + [("low", '{ path = "../low" }')])
    write_workspace(root, ["low", "high"])
    builder = Builder(compiler, Tree(root, rng), place, rng)
    path = root / "low/src/part.rs"
    for change in [None, body, new_function]:
        before = joined(builder.state)
        if change:
            path.write_text(change(rng, path.read_text()))
        if not builder.cargo("build")[0]:
            return "the second workspace for the order does not compile"
    again = [p.name for p, t in joined(builder.state).items() if before.get(p) != t]
    return f"one of others first: {len(again)} crates are joined again after the second edit" if len(again) > 1 else None


def run_tree(options, seed, place):
    """The number of steps with a difference, and of those that were errors in both."""
    rng = random.Random(seed)
    root = place / "ws"
    if options.tree:
        shutil.copytree(options.tree, root, symlinks=True, ignore=shutil.ignore_patterns("target", ".git"))
    else:
        make_tree(root, rng)
    tree = Tree(root, rng)
    builder = Builder(os.path.abspath(options.compiler), tree, place, rng)
    first = builder.cargo("build")
    if not first[0]:
        print(f"BAD rebuild: tree {seed} does not compile before any edit\n" + "\n".join(sorted(first[1]))[:3000])
        return 1, 0
    bad = errors = 0
    failed = False
    for step in range(options.edits):
        what, commands = tree.edit(failed), rng.choice(RUNS)
        failed = False
        for command in commands:
            after = builder.cargo(command)
            wrong = difference(after, builder.clean(command))
            failed |= not after[0]
            if options.verbose or wrong:
                print(f"tree {seed}, step {step}: {what}; {command} of {'+'.join(commands)}: {'error' if not after[0] else 'ok'}", flush=True)
            if wrong:
                print(f"BAD rebuild: {wrong}", flush=True)
                bad += 1
        errors += failed
        if bad:
            break
    return bad, errors


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("compiler")
    p.add_argument("-n", "--edits", type=int, default=12)
    p.add_argument("-s", "--seed", type=int, default=1)
    p.add_argument("--trees", type=int, default=3)
    p.add_argument("--tree", help="a workspace that compiles offline; it is copied")
    p.add_argument("-v", "--verbose", action="store_true")
    p.add_argument("--keep", action="store_true", help="leave the folders, to look at a difference")
    options = p.parse_args()
    rustversion.ask_by_number()
    bad = errors = 0
    trees = 1 if options.tree else options.trees
    if not options.tree:
        for test in [order, order_behind]:
            place = pathlib.Path(tempfile.mkdtemp(prefix="rebuild-")).resolve()
            wrong = test(os.path.abspath(options.compiler), place)
            shutil.rmtree(place)
            if wrong:
                sys.exit(f"BAD rebuild: {wrong}")
    for seed in range(options.seed, options.seed + trees):
        place = pathlib.Path(tempfile.mkdtemp(prefix="rebuild-")).resolve()
        b, e = run_tree(options, seed, place)
        bad, errors = bad + b, errors + e
        if options.keep:
            print(f"tree {seed}: {place}")
        else:
            shutil.rmtree(place)
    if bad:
        sys.exit(1)
    print(f"rebuild: ok, {trees} trees, {trees * options.edits} edits, {errors} of them errors")


if __name__ == "__main__":
    main()

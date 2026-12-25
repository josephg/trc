#!/usr/bin/python3
"""big_facts.py LAB : larger crates from crates.io, with their dependencies as cargo builds them; OUT/CRATE.pol for each in CRATES, where OUT is $OUT or LAB/big.
Also the wrapper that cargo calls: it runs rustc with the flags for facts, packs them and throws the facts away, as they take gigabytes."""
import os, shutil, subprocess, sys

CRATES = ["http", "syn", "regex_automata", "clap_builder", "hashbrown", "serde_derive", "itertools", "indexmap", "toml_edit", "tokio", "h2", "nom", "rayon", "image", "petgraph"]
MANIFEST = """[package]
name = "wanted"
version = "0.0.0"
edition = "2021"

[lib]
path = "lib.rs"

[dependencies]
http = "=0.2.0"
syn = { version = "2", features = ["full", "extra-traits", "visit", "visit-mut", "fold"] }
regex-automata = "=0.4.8"
clap_builder = "4"
hashbrown = "0.16"
serde_derive = "1"
itertools = "0.13"
indexmap = "2"
toml_edit = "0.22"
tokio = { version = "1", features = ["full"] }
h2 = "0.3"
nom = "7"
rayon = "1"
petgraph = "0.6"

[workspace]
"""

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import off


def wrapper(args):
    lab, out = os.environ["LAB"], os.environ["OUT"]
    name = args[args.index("--crate-name") + 1] if "--crate-name" in args else ""
    if name not in CRATES or "--test" in args or name.startswith("build_script"):
        os.execvp(args[0], args)
    to = f"{out}/{name}"
    shutil.rmtree(to, ignore_errors=True)
    os.makedirs(to)
    flags = ["-Zpolonius=next", "-Znll-facts", f"-Znll-facts-dir={to}/facts", "-Zdump-mir=polonius", f"-Zdump-mir-dir={to}/dump"]
    code = subprocess.run([*args, *flags], env={**os.environ, "RUSTC_BOOTSTRAP": "1"}).returncode
    if code == 0:
        size = subprocess.run(["du", "-sm", to], capture_output=True, text=True).stdout.split()[0]
        run = subprocess.run([f"{lab}/lab/target/release/polab", "pack", f"{out}/{name}.pol", to], capture_output=True, text=True)
        with open(f"{out}/log", "a") as f:
            f.write(f"{name} {size} MB of facts; {run.stdout.strip()} {run.stderr[-900:]}\n")
        compare_with_off(out, name, to, args)
    shutil.rmtree(to, ignore_errors=True)
    sys.exit(code)


def compare_with_off(out, name, to, args):
    """The same crate with the stable rules: does it compile, and have all regions the same values?"""
    flags = ["-Zpolonius=off", "-Zdump-mir=nll", f"-Zdump-mir-dir={to}/off/dump"]
    code = subprocess.run([*args, *flags], env={**os.environ, "RUSTC_BOOTSTRAP": "1"}, capture_output=True).returncode
    both, regions, differ = off.compare(to, f"{to}/off")
    with open(f"{out}/off.log", "a") as f:
        f.write(f"{name} exit {code} bodies {both} regions {regions} differ {differ}\n")


def main():
    lab = os.path.abspath(sys.argv[1])
    out = os.environ.get("OUT", f"{lab}/big")
    os.makedirs(f"{out}/project", exist_ok=True)
    with open(f"{out}/project/Cargo.toml", "w") as f:
        f.write(MANIFEST)
    open(f"{out}/project/lib.rs", "w").close()
    env = {**os.environ, "LAB": lab, "OUT": out, "CARGO_HOME": f"{lab}/cargo-home", "RUSTC_WRAPPER": os.path.abspath(__file__), "RUSTUP_AUTO_INSTALL": "0"}
    subprocess.run(["cargo", "clean"], cwd=f"{out}/project", env=env)
    subprocess.run(["cargo", "check", "-j", "2", "--keep-going"], cwd=f"{out}/project", env=env)


if len(sys.argv) == 2:
    main()
else:
    wrapper(sys.argv[1:])

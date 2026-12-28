#!/usr/bin/env python3
"""`derust build`, `check` and `run` in a small workspace: tests/build_command.py COMPILER

After each step the program has to print what the one of cargo with rustc prints; what derust tells has to be what it tells in a clean build without
a process that stays; and only what the step reaches may be done again: build scripts note when they run. The packages are all in the workspace, so nothing is downloaded."""
import os
import subprocess
import sys
import tempfile
import time

FILES = {
    "Cargo.toml": """[workspace]
members = ["app", "lib*"]
exclude = ["lib-out"]
resolver = "2"
[workspace.package]
version = "1.2.3"
edition = "2021"
[workspace.dependencies]
libone = { path = "libone", default-features = false }
[workspace.lints.rust]
unexpected_cfgs = { level = "warn", check-cfg = ["cfg(special)"] }
[profile.dev.package.libone]
opt-level = 1
""",
    "app/Cargo.toml": """[package]
name = "app"
version.workspace = true
edition.workspace = true
default-run = "app"
[features]
default = ["loud"]
loud = ["libone/loud"]
quiet = []
[dependencies]
libone = { workspace = true, features = ["extra"] }
made = { path = "../libmacro", package = "libmacro" }
[target.'cfg(windows)'.dependencies]
libwin = { path = "../libwin" }
[build-dependencies]
libone = { path = "../libone", default-features = false }
[lints]
workspace = true
[[bin]]
name = "second"
required-features = ["quiet"]
""",
    "app/src/main.rs": """#![warn(unused_variables)]
use made::Name;
#[derive(Name)]
struct Thing;
include!(concat!(env!("OUT_DIR"), "/made.rs"));
fn main() {
    println!("{} {} {} {}", Thing::name(), libone::say(), MADE, env!("FROM_SCRIPT"));
    println!("{} {} {:?}", env!("CARGO_PKG_VERSION"), env!("CARGO_BIN_NAME"), std::env::args().skip(1).collect::<Vec<_>>());
    println!("{}", if cfg!(special) { "special" } else { "plain" });
}
""",
    "app/src/bin/second.rs": 'fn main() { println!("second {}", libone::say()); }\n',
    "app/build.rs": """fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let text = std::fs::read_to_string("text.txt").unwrap();
    std::fs::write(format!("{out}/made.rs"), format!("const MADE: &str = {:?};", text.trim())).unwrap();
    println!("cargo:rustc-env=FROM_SCRIPT={}+{}", libone::say(), std::env::var("DEP_NATIVE_NUMBER").unwrap());
    println!("cargo::rustc-cfg=special");
    println!("cargo:rerun-if-changed=text.txt");
    println!("cargo:rerun-if-env-changed=ASKED");
    note("app");
}
fn note(who: &str) {
    use std::io::Write;
    let path = std::env::var("NOTES").unwrap();
    writeln!(std::fs::OpenOptions::new().append(true).create(true).open(path).unwrap(), "{who} {:?}", std::env::var("ASKED").ok()).unwrap();
}
""",
    "app/text.txt": "first text\n",
    "libone/Cargo.toml": """[package]
name = "libone"
version = "0.1.0"
edition = "2018"
links = "native"
[features]
default = ["never"]
never = []
extra = []
loud = []
""",
    "libone/build.rs": """fn main() {
    println!("cargo:number=42");
    println!("cargo:rerun-if-changed=build.rs");
    use std::io::Write;
    let path = std::env::var("NOTES").unwrap();
    writeln!(std::fs::OpenOptions::new().append(true).create(true).open(path).unwrap(), "libone").unwrap();
}
""",
    "libone/src/lib.rs": """pub fn say() -> String {
    let mut l = vec!["one"];
    if cfg!(feature = "never") { l.push("never"); }
    if cfg!(feature = "extra") { l.push("extra"); }
    if cfg!(feature = "loud") { l.push("loud"); }
    l.join("-")
}
""",
    "libmacro/Cargo.toml": '[package]\nname = "libmacro"\nversion = "0.1.0"\nedition = "2021"\n[lib]\nproc-macro = true\n',
    "libmacro/src/lib.rs": """use proc_macro::{TokenStream, TokenTree};
#[proc_macro_derive(Name)]
pub fn name(t: TokenStream) -> TokenStream {
    let name = t.into_iter().filter_map(|t| match t { TokenTree::Ident(i) => Some(i.to_string()), _ => None }).last().unwrap();
    format!("impl {name} {{ fn name() -> &'static str {{ \\"<{name}>\\" }} }}").parse().unwrap()
}
""",
    "libwin/Cargo.toml": '[package]\nname = "libwin"\nversion = "0.1.0"\nedition = "2021"\n',
    "libwin/src/lib.rs": 'compile_error!("only for windows");\n',
}


class Test:
    def __init__(self, compiler, folder):
        self.compiler, self.folder, self.failed = compiler, folder, 0
        for name, text in FILES.items():
            self.write(name, text)
        self.environment = {**os.environ, "NOTES": f"{folder}/notes", "CARGO_NET_OFFLINE": "true", "CARGO_TERM_COLOR": "never"}

    def write(self, name, text):
        path = f"{self.folder}/ws/{name}"
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)

    def replace(self, name, old, new):
        with open(f"{self.folder}/ws/{name}") as f:
            text = f.read()
        assert old in text, (name, old)
        self.write(name, text.replace(old, new))

    def call(self, program, words, at="app", **more):
        done = subprocess.run([program, *words], cwd=f"{self.folder}/ws/{at}", env={**self.environment, **more}, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=300)
        notes = []
        if os.path.exists(f"{self.folder}/notes"):
            with open(f"{self.folder}/notes") as f:
                notes = sorted(line.split()[0] for line in f)
            os.remove(f"{self.folder}/notes")
        return done.returncode, done.stdout, done.stderr, notes

    @staticmethod
    def of_compiler(told):
        """The errors and warnings, each with its place. Which of two crates that are wrong is told first, or at all, is up to the threads; and a process
        that stays tells some notes only once."""
        lines = told.splitlines()
        return {(line, place) for line, place in zip(lines, lines[1:]) if line.startswith(("error", "warning")) and place.strip().startswith("-->") and "Cargo.toml" not in place}

    def stops(self):
        """A process stays, `derust stop` ends it, and none stays if the configuration says so."""
        counts = []
        for keep in ("", "[derust]\nkeep = false\n"):
            self.write(".cargo/config.toml", keep)
            self.replace("app/src/main.rs", "fn main() {", "fn main() { ")
            _, _, told, _ = self.call(self.compiler, ["build"], TMPDIR=self.folder)
            counts.append(("Staying in process" in told, self.call(self.compiler, ["stop"], TMPDIR=self.folder)[2].split(".")[0].split()[-1]))
        os.remove(f"{self.folder}/ws/.cargo/config.toml")
        good = counts == [(True, "1"), (False, "0")]
        print(("ok " if good else f"FAILED {counts} ") + "a process stays, and can be ended")
        self.failed += not good

    def step(self, what, words, ran, has=None, **more):
        """`ran`: the build scripts that have to run now, or None for any. `has`: what the output must have, or for errors what is told."""
        if words[0] == "run":
            wanted = self.call("cargo", words, **more)
        time.sleep(0.1)  # what changed a moment before a build counts as changed the next time too
        code, out, told, notes = self.call(self.compiler, words, **more)
        wrong = []
        clean = tempfile.mkdtemp(dir=self.folder)
        alone = self.call(self.compiler, words[:1] + ["--target-dir", clean] + words[1:], **{**more, "DERUST_KEEP": "0"})
        if (alone[0], self.of_compiler(alone[2])) != (code, self.of_compiler(told)):
            wrong.append(f"a clean build ends with {alone[0]} and tells:\n{alone[2][-1500:]}")
        if words[0] == "run" and (code, out) != wanted[:2]:
            wrong.append(f"cargo: {wanted[:2]}\n  derust: {(code, out)}\n  cargo told: {wanted[2][-600:]}")
        if ran is not None and notes != ran:
            wrong.append(f"these scripts ran: {notes}, and not {ran}")
        if has and has not in told + out:
            wrong.append(f"`{has}` is not in what it said")
        print(("FAILED " if wrong else "ok ") + what, flush=True)
        if wrong:
            self.failed += 1
            print("\n".join(f"  {x}" for x in wrong) + "\n  it told:\n" + told[-1500:])


def main():
    compiler = os.path.abspath(sys.argv[1])
    with tempfile.TemporaryDirectory() as folder:
        t = Test(compiler, folder)
        # No lock file yet: cargo makes it.
        t.step("a clean build", ["build"], ["app", "libone", "libone"], "Asking cargo")
        t.step("run", ["run", "--", "a", "b c"], [])
        t.step("nothing to do", ["build"], [], "Finished")
        t.stops()
        t.replace("app/src/main.rs", "println!(\"{} {} {} {}\"", "println!(\"now {} {} {} {}\"")
        t.step("an edit in the program", ["run"], [])
        t.replace("libone/src/lib.rs", '"one"', '"uno"')
        t.step("an edit in a library that a script uses too", ["run"], ["app"])
        t.write("app/text.txt", "second text\n")
        t.step("a file that a script reads", ["run"], ["app"])
        t.step("a variable that a script asks for", ["run"], ["app"], ASKED="now")
        t.replace("libone/build.rs", "number=42", "number=43")
        t.step("the metadata of a script", ["run"], None)
        t.replace("libmacro/src/lib.rs", "<{name}>", "[{name}]")
        t.step("an edit in a macro", ["run"], [])
        t.step("other features", ["run", "--no-default-features", "--features", "quiet"], None)
        t.step("another program", ["run", "--bin", "second", "--features", "quiet"], None)
        t.step("a program without its features", ["build", "--bin", "second"], None, "needs the features")
        t.step("release", ["run", "--release"], None)
        t.step("check", ["check"], None, "Finished")
        t.replace("app/src/main.rs", "fn main() {", "fn main() {\n    let x: u8 = \"no\";")
        t.step("an error", ["build"], [], "E0308")
        t.step("the same error once more", ["build"], [], "E0308")
        t.replace("app/src/main.rs", "\n    let x: u8 = \"no\";", "\n    let unused = 1;")
        t.step("a warning", ["run"], [], "unused variable")
        t.step("the warning is told again", ["build"], [], "unused variable")
        t.replace("libone/src/lib.rs", "let mut l =", "let _small: u8 = 256;\n    let mut l =")
        t.step("a lint in a library that is an error", ["build"], None, "literal out of range")
        t.replace("libone/src/lib.rs", "let _small: u8 = 256;", "let _small: u8 = 255;")
        t.step("mended", ["run"], ["app"])
        t.replace("app/src/main.rs", "fn main() {", "mod more;\nfn main() {\n    more::f();")
        t.write("app/src/more.rs", 'pub fn f() { println!("more"); }\n')
        t.step("a new file", ["run"], [])
        t.write("app/src/more.rs", 'pub fn f() { println!("{}", include_str!("../text.txt")); }\n')
        t.step("a body that asks for another file", ["run"], [])
        t.write("app/text.txt", "third text\n")
        t.step("that file", ["run"], ["app"])
        t.step("the whole workspace, but for one", ["check", "--workspace", "--exclude", "libwin"], None, "Finished")
        t.step("an option that is not known", ["build", "--timings"], [], "`--timings` is not supported")
        t.replace("app/Cargo.toml", 'version.workspace = true', 'version = "2.0.0"')
        t.step("another version", ["run"], None)
    print(f"{t.failed} failed")
    sys.exit(bool(t.failed))


main()

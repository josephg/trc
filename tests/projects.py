#!/usr/bin/env python3
"""tests/projects.py DERUST [TIMES] [-jN]: small projects, each compiled in one process (docs/design/engine.md) TIMES times (5) by N threads (8).
Each of its programs has to say what it should, and to be the same file every time. Needs nothing but the compiler: a build with debug assertions checks itself by this too."""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

# Per project its crates: name, "lib" or "bin", what it needs, its text, and what the program has to print.
PROJECTS = {
    # A declaration of a library is another fn or static in each program that has one of that name.
    "links": [
        (
            "below",
            "lib",
            [],
            'extern "C" { fn who_am_i() -> i32; static WHOSE: i32; }\n'
            "pub fn who() -> i32 { unsafe { who_am_i() } }\npub fn whose() -> i32 { unsafe { WHOSE } }\n"
            "pub fn any<T: Into<i32>>(x: T) -> i32 { unsafe { who_am_i() + x.into() } }",
            None,
        ),
        *(
            (
                f"p{i}",
                "bin",
                ["below"],
                f'#[no_mangle] extern "C" fn who_am_i() -> i32 {{ {i} }}\n#[no_mangle] static WHOSE: i32 = {i * 100};\n'
                'fn main() { println!("{} {} {}", below::who(), below::whose(), below::any(1u8)); }',
                f"{i} {i * 100} {i + 1}",
            )
            for i in range(1, 9)
        ),
    ],
    # Many crates at once enter items and impls in the same lists, and ask for them.
    "lists": [
        ("base", "lib", [], "pub trait Shown { fn shown(&self) -> u32; fn len(&self) -> u32 { self.shown() } }", None),
        *(
            (
                f"l{i}",
                "lib",
                ["base"],
                "".join(
                    f"pub struct S{k}(pub u32);\nimpl base::Shown for S{k} {{ fn shown(&self) -> u32 {{ self.0 + {k} }} }}\n"
                    f"impl base::Shown for Box<S{k}> {{ fn shown(&self) -> u32 {{ (**self).shown() * 2 }} }}\n"
                    f"pub trait T{k} {{ fn shown_{k}(&self) -> u32; fn push(&self) -> u32 {{ self.shown_{k}() + 1 }} }}\n"
                    f"impl T{k} for S{k} {{ fn shown_{k}(&self) -> u32 {{ base::Shown::len(self) }} }}\n"
                    for k in range(40)
                )
                + "pub fn sum() -> u32 { use base::Shown; let mut v = Vec::new(); v.push(0);\n"
                + "".join(f"v.push(S{k}(1).push() + Box::new(S{k}(1)).shown());\n" for k in range(40))
                + "v.iter().sum() }",
                None,
            )
            for i in range(24)
        ),
        (
            "sums",
            "bin",
            [f"l{i}" for i in range(24)],
            "fn main() { println!(\"{}\", " + " + ".join(f"l{i}::sum()" for i in range(24)) + "); }",
            str(24 * sum((1 + k) + 1 + 2 * (1 + k) for k in range(40))),
        ),
    ],
    # Macros by many paths, and expansions while other crates are read.
    "macros": [
        *(
            (
                f"m{i}",
                "lib",
                [f"m{i - 1}"] if i % 6 else [],
                f"#[macro_export] macro_rules! add{i} {{ ($x:expr) => {{ {{ #[allow(unused_parens)] let y = ($x); y + {i} }} }} }}\n"
                + (f"pub use m{i - 1}::add{i - 1} as before;\n" if i % 6 else "")
                + "mod inner { #[allow(unused_imports)] pub(crate) use crate::own; }\n"
                + "#[macro_export] macro_rules! own { ($($x:expr),*) => { 0 $(+ $x)* } }\n"
                + "".join(f"pub fn f{k}() -> u32 {{ inner::own!(add{i}!({k}), {'before!(1)' if i % 6 else '1'}) }}\n" for k in range(30))
                + "pub fn sum() -> u32 { " + " + ".join(f"f{k}()" for k in range(30)) + " }",
                None,
            )
            for i in range(24)
        ),
        (
            "calls",
            "bin",
            [f"m{i}" for i in range(24)],
            "fn main() { println!(\"{}\", " + " + ".join(f"m{i}::sum()" for i in range(24)) + "); }",
            str(sum(k + i + (1 + i - 1 if i % 6 else 1) for i in range(24) for k in range(30))),
        ),
    ],
}


def plan(crates, at):
    """The text of the plan for `DERUST_WORLD`, the crates written to `at`."""
    lines, number = [], {c[0]: i for i, c in enumerate(crates)}
    below = {}
    for name, kind, needs, text, _ in crates:
        (at / f"{name}.rs").write_text(text)
        below[name] = sorted({n for d in needs for n in [d, *below[d]]}, key=number.get)
        words = ["--crate-name", name, "--edition=2021", str(at / f"{name}.rs"), "--crate-type", kind, "--out-dir", str(at)]
        words += ["--emit=metadata,link" if kind == "lib" else "--emit=link", "-C", f"metadata={name}", "-C", f"extra-filename=-{name}"]
        words += ["-L", f"dependency={at}", *(w for d in needs for w in ("--extern", f"{d}={at}/lib{d}-{d}.rmeta"))]
        head = ["L" if kind == "lib" else "P", " ".join(str(number[n]) for n in below[name])]
        lines.append("\x1f".join([*head, "\x1d" + str(at), *words]))
    return "\n".join(lines) + "\n"


def run(derust, name, crates, times, threads):
    bad, first = [], {}
    with tempfile.TemporaryDirectory() as d:
        at = Path(d)
        (at / "plan").write_text(plan(crates, at))
        for n in range(times):
            programs = {c[0]: (at / f"{c[0]}-{c[0]}", c[4]) for c in crates if c[1] == "bin"}
            for file, _ in programs.values():
                file.unlink(missing_ok=True)
            env = {**os.environ, "DERUST_WORLD": str(at / "plan")}
            try:
                r = subprocess.run([derust, "x.rs", threads], env=env, capture_output=True, text=True, timeout=60)
            except subprocess.TimeoutExpired:
                bad.append(f"{name}: hangs")
                continue
            if r.returncode != 0:
                bad.append(f"{name}: exit {r.returncode}\n{(r.stderr + r.stdout)[-500:]}")
                continue
            for p, (file, says) in programs.items():
                out = subprocess.run([file], capture_output=True, text=True, timeout=10).stdout.strip()
                if out != says:
                    bad.append(f"{name}: {p} says {out!r}, not {says!r}")
                if first.setdefault(p, file.read_bytes()) != file.read_bytes():
                    bad.append(f"{name}: {p} is another file than the first time")
    return bad


def main():
    threads = next((a for a in sys.argv[1:] if a.startswith("-j")), "-j8")
    args = [a for a in sys.argv[1:] if not a.startswith("-j")]
    derust, times = os.path.abspath(args[0]), int(args[1]) if len(args) > 1 else 5
    bad = [b for name, crates in PROJECTS.items() for b in run(derust, name, crates, times, threads)]
    for b in bad[:12]:
        print("BAD", b)
    print(f"projects: {len(PROJECTS)} projects {times} times, {len(bad)} bad")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()

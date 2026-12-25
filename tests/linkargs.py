#!/usr/bin/env python3
"""linkargs.py COMPILER : `-C link-arg` and `-C link-args`: what is carried out, what is known to change nothing, and what is refused, only where something is linked."""
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

COMPILER = os.path.abspath(sys.argv[1])
MAC = sys.platform == "darwin"
bad = []


def run(*command):
    return subprocess.run([str(c) for c in command], capture_output=True, text=True, timeout=30, stdin=subprocess.DEVNULL)


def check(what, got, wanted):
    if got != wanted:
        bad.append(what)
        print(f"BAD linkargs, {what}: {got!r}, not {wanted!r}")


def compile(source, *options):
    return run(COMPILER, "--edition", "2021", source, *options)


def output(what, *options, source):
    """What the program made with these options prints."""
    made = compile(source, "-o", "program", *options)
    if made.returncode:
        return check(what, made.stderr, "a program")
    done = run("./program")
    return done.stdout if done.returncode == 0 else f"exit code {done.returncode}: {done.stderr[-300:]}"


def libraries():
    """`lib/libdy` for the loader, found only by a path in the program, and `libst.a`."""
    os.mkdir("lib")
    pathlib.Path("dy.c").write_text("int twice(int x) { return 2 * x; }\n")
    pathlib.Path("program.rs").write_text('extern "C" { fn twice(x: i32) -> i32; }\nfn main() { println!("{}", unsafe { twice(21) }); }\n')
    name = "@rpath/libdy.dylib" if MAC else "libdy.so"
    shared = ["-dynamiclib", "-install_name", name, "-o", "lib/libdy.dylib"] if MAC else ["-shared", "-fPIC", f"-Wl,-soname,{name}", "-o", "lib/libdy.so"]
    for command in [["cc", "dy.c", *shared], ["cc", "-fPIC", "-c", "dy.c", "-o", "dy.o"], ["ar", "rcs", "libst.a", "dy.o"]]:
        done = run(*command)
        if done.returncode:
            sys.exit(f"BAD linkargs: {command}: {done.stderr}")


def carried_out():
    near = "@loader_path/lib" if MAC else "$ORIGIN/lib"
    libraries()
    check("-l, -L and -rpath", output("-l", "-C", f"link-args=-Llib -ldy -Wl,-rpath,{near}", source="program.rs"), "42\n")
    check("-rpath of two", output("-rpath", "-L", "lib", "-l", "dy", "-C", "link-arg=-Wl,-rpath,/nowhere", "-C", f"link-arg=-Wl,-rpath={near}", source="program.rs"), "42\n")
    check("an archive by its file", output("an archive", "-C", "link-arg=libst.a", source="program.rs"), "42\n")
    check("-Bstatic", output("-Bstatic", "-C", "link-args=-L. -Wl,-Bstatic -lst -Wl,-Bdynamic", source="program.rs"), "42\n")
    if MAC:
        # 64 MB in place of 8.
        pathlib.Path("deep.rs").write_text("#[inline(never)] fn f(n: u32) -> u32 { let l = std::hint::black_box([n; 4096]); if n == 0 { 0 } else { f(n - 1) + l[9] - n + 1 } }\nfn main() { println!(\"{}\", f(400)); }\n")
        check("-stack_size", output("-stack_size", "-C", "link-arg=-Wl,-stack_size,0x4000000", source="deep.rs"), "400\n")
        check("the usual stack is too small for it", "overflowed" in output("usual stack", source="deep.rs"), True)


def for_wasm():
    pathlib.Path("w.rs").write_text('#[no_mangle] pub extern "C" fn seven() -> i32 { 7 }\nfn main() {}\n')
    target = ["--target", "wasm32-unknown-unknown", "-o", "w.wasm"]
    made = compile("w.rs", *target, "-C", "link-args=--export=seven --export=__heap_base --export=__stack_pointer --export=__heap_base --export-if-defined=none -z stack-size=65536")
    check("--export", (made.returncode, "error" in made.stderr), (0, False))
    text = pathlib.Path("w.wasm").read_bytes()
    check("names of exports", [text.count(n) for n in [b"\x0b__heap_base\x03", b"\x0f__stack_pointer\x03"]], [1, 1])
    if shutil.which("wasmtime"):
        done = run("wasmtime", "run", "--invoke", "seven", "w.wasm")
        check("a module with more exports", done.stdout, "7\n")
    check("a name that is nowhere", "symbol exported via --export not found: none" in compile("w.rs", *target, "-C", "link-arg=--export=none").stderr, True)


def refused():
    pathlib.Path("e.rs").write_text("fn main() {}\n")
    known = "-fuse-ld=mold -Wl,-O1,--as-needed,-z,now -Wl,--icf=all -pthread -undefined dynamic_lookup"
    check("harmless ones", output("harmless", "-C", f"link-args={known}", source="e.rs"), "")
    done = compile("e.rs", "-o", "e", "-C", "link-arg=-Wl,--export-dynamic")
    check("--export-dynamic", (done.returncode, done.stderr.startswith("warning: the link argument")), (0, True))
    done = compile("e.rs", "-o", "e", "-C", "link-arg=-Wl,--defsym=a=1", "-C", "link-arg=-Tx.ld")
    check("unknown ones", (done.returncode, "`--defsym=a=1`, `-Tx.ld`" in done.stderr), (1, True))
    for what, options in [("a library", ["--crate-type", "lib", "-o", "libe.rlib"]), ("cargo check", ["--emit", "metadata", "-o", "libe.rmeta"])]:
        check(f"unknown ones for {what}", compile("e.rs", *options, "-C", "link-arg=-Tx.ld").returncode, 0)


def main():
    with tempfile.TemporaryDirectory(prefix="linkargs-") as folder:
        os.chdir(folder)
        if shutil.which("cc"):
            carried_out()
        for_wasm()
        refused()
        os.chdir("/")
    if bad:
        sys.exit(1)
    print("linkargs: ok")


main()

#!/usr/bin/env python3
"""moves.py COMPILER: with `-O`, 8 bytes that are only moved go as one piece, not one byte after the other.

`mem::swap` and the sorts of the library move `MaybeUninit<[u8; 8]>`. Taken apart into bytes, HashMap::insert took a tenth longer."""
import glob
import os
import re
import shutil
import subprocess
import sys
import tempfile
sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), '../tools'))
import rustversion  # rustc of the version that we follow

PROGRAM = """
use std::mem::MaybeUninit;
type M = MaybeUninit<[u8; 8]>;
#[inline(never)]
fn swap(x: &mut M, y: &mut M, z: &mut u32) { *z = 0x1234567; let a = *x; let b = *y; *x = b; *y = a; }
fn main() {
    let (mut x, mut y, mut z) = (M::new([1; 8]), M::new([2; 8]), 0);
    swap(&mut x, &mut y, &mut z);
    println!("{:?} {:?} {z}", unsafe { x.assume_init() }, unsafe { y.assume_init() });
}
"""


def disassembler():
    """LLVM's: GNU's wants sections in ELF, and our files have none."""
    # Any toolchain of rustup may have it, with its llvm-tools: on simbox it is not the one that is in use.
    toolchains = os.environ.get("RUSTUP_HOME", os.path.expanduser("~/.rustup")) + "/toolchains"
    return shutil.which("llvm-objdump") or next(iter(glob.glob(toolchains + "/*/lib/rustlib/*/bin/llvm-objdump")), "objdump")


def main():
    with tempfile.TemporaryDirectory() as tmp:
        source, program = os.path.join(tmp, "a.rs"), os.path.join(tmp, "a")
        with open(source, "w") as f:
            f.write(PROGRAM)
        target = ["--target", "x86_64-unknown-linux-gnu"]
        subprocess.run([sys.argv[1], "-O", *target, source, "-o", program], check=True)
        code = subprocess.run([disassembler(), "-d", program], capture_output=True, text=True).stdout
    found = re.search(r"0x1234567.*?\sret", code, re.S)
    if not found:
        print("NOT RUN: moves: objdump shows no code")
        return int(sys.platform == "linux")
    lines = found[0].splitlines()
    if len(lines) > 16 or "movzb" in found[0]:
        print(f"moves: BAD: {len(lines)} instructions swap two times 8 bytes")
        return 1
    print("moves: ok")
    return 0


sys.exit(main())

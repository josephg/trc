#!/usr/bin/env python3
"""gathertest.py [--avx512] [--seed S] FILE: writes a program that calls each stable fn of core::arch::x86_64 that reads or writes
memory by a mask or by indices: gathers, scatters, compress and expand, masked loads and stores. Without --avx512 those of AVX and AVX2.

The memory is one page between two that cannot be touched. Lanes that are on often lie at its very ends, those that are off mostly
outside. Indices are negative, too, and lanes overlap, of which the highest wins. The program prints a hash of what each fn gives and,
if it writes, of the page. tools/simdfuzz.py compares that with what the program of rustc prints.
"""
import argparse, re, subprocess
import rustversion  # rustc of the version that we follow

CORE = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip() + "/lib/rustlib/src/rust/library/stdarch/crates/core_arch/src"
AVX2 = ["x86/avx.rs", "x86/avx2.rs"]
AVX512 = ["x86/avx512f.rs", "x86/avx512bw.rs", "x86/avx512dq.rs", "x86/avx512vbmi2.rs", "x86_64/avx512f.rs"]
FN = re.compile(r"((?:^#\[(?:[^\n]|\n(?!\n|pub|#\[))*\n)+)pub (?:const )?(?:unsafe )?fn (\w+)(?:<[^>]*>)?\s*\(([^)]*)\)\s*(?:->\s*([^\s{]+)\s*)?\{", re.M)
WANTED = re.compile(r"gather|scatter|compressstoreu|expandloadu|maskz?_(load|store)|maskload|maskstore")
SIZES = {"epi8": 1, "epi16": 2, "epi32": 4, "ps": 4, "ss": 4, "epi64": 8, "pd": 8, "sd": 8}
ROUNDS = 60

HEAD = r"""#![allow(warnings)]
use core::arch::x86_64::*;

unsafe extern "C" {
    fn mmap(at: *mut u8, size: usize, access: i32, flags: i32, file: i32, from: i64) -> *mut u8;
    fn mprotect(at: *mut u8, size: usize, access: i32) -> i32;
}

const PAGE: i64 = 4096;
static mut STATE: u64 = 1;

fn next() -> u64 {
    unsafe {
        STATE = STATE.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (STATE ^ STATE >> 29).wrapping_mul(0x9E3779B97F4A7C15) >> 7
    }
}

fn below(n: i64) -> i64 {
    (next() % n as u64) as i64
}

#[repr(C, align(64))]
struct Bytes([u8; 64]);

impl Bytes {
    fn any() -> Bytes {
        Bytes(core::array::from_fn(|_| next() as u8))
    }

    fn put(&mut self, lane: usize, size: usize, value: i64) {
        self.0[lane * size..][..size].copy_from_slice(&value.to_le_bytes()[..size]);
    }

    fn to<T: Copy>(&self) -> T {
        unsafe { self.0.as_ptr().cast::<T>().read_unaligned() }
    }
}

struct Hash(u64);

impl Hash {
    fn add(&mut self, bytes: *const u8, size: usize) {
        for i in 0..size {
            self.0 = (self.0 ^ unsafe { *bytes.add(i) } as u64).wrapping_mul(0x100000001b3);
        }
    }

    fn value<T>(&mut self, x: T) {
        self.add((&raw const x).cast(), size_of::<T>());
    }
}

/// The first byte that can be touched.
fn page() -> *mut u8 {
    unsafe {
        let all = mmap(core::ptr::null_mut(), 3 * PAGE as usize, 0, 0x22, -1, 0);
        let page = all.add(PAGE as usize);
        assert_eq!(mprotect(page, PAGE as usize, 3), 0);
        page
    }
}

fn fill(page: *mut u8) {
    for i in 0..PAGE as usize / 8 {
        unsafe { page.cast::<u64>().add(i).write(next() << 20 ^ next()) };
    }
}

/// Which of `n` lanes are on: none, all or some.
fn lanes_on(round: usize, n: usize) -> u64 {
    let all = u64::MAX >> (64 - n);
    match round % 6 {
        0 => 0,
        1 => all,
        2 => 1 << next() % n as u64,
        _ => next() << 20 & all | next() & all & 0xff,
    }
}

/// A mask as an integer. Bits for which there is no lane mean nothing.
fn bits(on: u64, n: usize) -> u64 {
    if n == 64 { on } else { on | next() << n }
}

/// A mask as a vector: the highest bit of a lane counts.
fn signs(on: u64, n: usize, size: usize) -> Bytes {
    let mut mask = Bytes::any();
    for i in 0..n {
        let top = &mut mask.0[(i + 1) * size - 1];
        *top = *top & 0x7f | ((on >> i & 1) as u8) << 7;
    }
    mask
}

/// Indices of `wide` bytes for lanes of `size` bytes, and what they count from, as an offset in the page.
fn indices(on: u64, n: usize, size: i64, wide: usize, scale: i64) -> (Bytes, i64) {
    let mut list = Bytes::any();
    let base = below(PAGE);
    let last = PAGE - size;
    let mut before = below(last + 1);
    for i in 0..n {
        let at = if on >> i & 1 != 0 {
            match next() % 5 {
                0 => last,
                1 => 0,
                2 => before.clamp(0, last),
                3 => (before + below(2 * size) - size).clamp(0, last),
                _ => below(last + 1),
            }
        } else {
            match next() % 4 {
                0 => PAGE + below(PAGE - 8 - scale),
                1 => -below(PAGE - 8 - scale) - 1,
                2 => last + 1,
                // Whatever has been there: far away.
                _ => continue,
            }
        };
        let mut index = (at - base).div_euclid(scale);
        if on >> i & 1 != 0 && base + index * scale < 0 {
            index += 1;
        }
        before = base + index * scale;
        list.put(i, wide, index);
    }
    (list, base)
}

/// Where lanes of `size` bytes begin that lie one after the other, so that those that are on are in the page.
fn beside(on: u64, size: i64, align: i64) -> i64 {
    if on == 0 {
        return PAGE;
    }
    let first = on.trailing_zeros() as i64 * size;
    let end = (64 - on.leading_zeros()) as i64 * size;
    let at = match next() % 3 {
        0 => PAGE - end,
        1 => -first,
        _ => below(PAGE - end),
    };
    if align == 1 { at } else { below(PAGE / align) * align }
}

"""


def bits_of(vector):
    return int(re.search(r"\d+", vector)[0])


def functions(files):
    """(name, features, [(parameter, type)], result or None) of all that are stable."""
    for file in files:
        with open(f"{CORE}/{file}") as f:
            text = f.read()
        for attributes, name, parameters, result in FN.findall(text):
            unstable = re.search(r"\bunstable\(", attributes) and not re.search(r"\bstable\(feature", attributes)
            if not WANTED.search(name) or unstable:
                continue
            features = ",".join(re.findall(r'target_feature\(enable = "([^"]*)"', attributes))
            pairs = [tuple(part.strip().split(": ")) for part in parameters.split(",") if part.strip()]
            yield name, features, pairs, result


def arguments(pairs, at):
    """The text of the arguments: indices, masks, the address and values, by what the parameters are called."""
    texts = []
    for name, kind in pairs:
        if kind.startswith("*"):
            texts.append(f"page.wrapping_offset({at} as isize) as {kind}")
        elif name in ("offsets", "vindex"):
            texts.append("list.to()")
        elif kind.startswith("__mmask"):
            texts.append(f"bits(on, n) as {kind}")
        elif name == "mask":
            texts.append("signs(on, n, size).to()")
        else:
            texts.append("Bytes::any().to()")
    return ", ".join(texts)


def test_of(name, features, pairs, result):
    """The fn that tests one of them."""
    size = SIZES[name.split("_")[-1]]
    types = dict(pairs)
    writes = result == ""
    vector = types.get("a", types.get("src")) if writes else result
    lanes = 1 if name.endswith(("_ss", "_sd")) else bits_of(vector) // 8 // size
    list_type = types.get("offsets", types.get("vindex"))
    masked = any(kind.startswith("__mmask") or key == "mask" for key, kind in pairs)
    if list_type:
        wide = int(re.search(r"_i(32|64)", name)[1]) // 8
        lanes = min(lanes, bits_of(list_type) // 8 // wide)
        place = [f"let (list, at) = indices(on, n, {size}, {wide}, SCALE);"]
    elif re.search("compress|expand", name):
        place = [f"let at = beside(u64::MAX.checked_shr(64 - on.count_ones()).unwrap_or(0), {size}, 1);"]
    else:
        aligned = re.search(r"mask[z]?_(load|store)_", name) and lanes > 1
        place = [f"let at = beside(on, {size}, {bits_of(vector) // 8 if aligned else 1});"]
    call = f"{name}{'::<S>' if list_type else ''}({arguments(pairs, 'at')})"
    lines = [
        f"let (n, size) = ({lanes}, {size});",
        "let on = lanes_on(round, n);" if masked else "let on = u64::MAX >> (64 - n);",
        *place,
        *(["fill(page);", f"{call};", "hash.add(page, PAGE as usize);"] if writes else [f"hash.value({call});"]),
    ]
    scale = "<const S: i32>" if list_type else ""
    body = "\n        ".join(line.replace("SCALE", "S as i64") for line in lines)
    return f"""#[target_feature(enable = "{features}")]
unsafe fn t{name}{scale}(page: *mut u8, hash: &mut Hash) {{
    for round in 0..{ROUNDS} {{
        {body}
    }}
}}

"""


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--avx512", action="store_true")
    parser.add_argument("--seed", type=int, default=0)
    parser.add_argument("file")
    args = parser.parse_args()
    tests, calls = [], []
    for name, features, pairs, result in functions(AVX512 if args.avx512 else AVX2):
        tests.append(test_of(name, features, pairs, result))
        scales = [f"::<{scale}>" for scale in (1, 2, 4, 8)] if re.search("gather|scatter", name) else [""]
        for scale in scales:
            # Said before the call, too: that names the one which is ended by the system.
            calls.append(f'print!("{name}{scale} ");\n        let mut hash = Hash(7);\n        t{name}{scale}(page, &mut hash);\n        println!("{{:016x}}", hash.0);')
    body = "\n        ".join(calls)
    with open(args.file, "w") as file:
        file.write(f"{HEAD}{''.join(tests)}fn main() {{\n    let page = page();\n    unsafe {{\n        STATE = {args.seed * 2 + 1};\n        fill(page);\n        {body}\n    }}\n}}\n")
    print(f"{len(tests)} fns")


main()

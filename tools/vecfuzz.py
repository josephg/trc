#!/usr/bin/env python3
"""vecfuzz.py --cc COMPILER [-n PROGRAMS] [-s SEED] [-j JOBS] [--keep DIR] [--wasm] : fns with many vectors at once, against rustc (x86-64, arm64, wasm).

Random fns with variables of `__m128i` and `__m256i`, with operations, loops, branches, calls that nobody takes in, copies through
pointers, parts that are read and written alone, arrays and structs of vectors, and options of them. They see what
tools/simdfuzz.py does not, which tries each operation by itself: which vector is in which register, and when it has to be in memory
(core/src/vecs.rs). Each program is compiled by rustc and in several ways by COMPILER, and must print the same.
Fns that ask first whether there is AVX are called once more in a run that is told there is none. That run is followed instruction by
instruction: nothing of AVX may be among those of the program.
"""
import argparse
import concurrent.futures
import os
import random
import shutil
import subprocess
import sys
import tempfile

import rustversion  # noqa: F401  rustc of the version that we follow

IS_ARM = os.uname().machine in ("arm64", "aarch64")
# The default has AVX. Whether code asks before it uses that can only be seen without.
OLD = [] if IS_ARM else ["-C", "target-cpu=x86-64"]
WAYS = [["-O", *OLD], ["-O", "-C", "opt=-vectors", *OLD], ["-O"], ["-C", "debug-assertions=off", *OLD], ["-O", "-C", "opt=-inline"], ["-Omax", "-C", "opt=-vectors"]]
HEAD = """#![allow(unused, unsafe_op_in_unsafe_fn, unused_unsafe)]
use std::arch::x86_64::*;
#[derive(Clone, Copy)] struct Pair128 { a: __m128i, n: u32, b: __m128i }
#[derive(Clone, Copy)] struct Pair256 { a: __m256i, n: u32, b: __m256i }
#[inline(never)] fn mix(x: u64) -> u64 { std::hint::black_box(x).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(23) }
#[inline(never)] fn float(x: f64) -> f64 { std::hint::black_box(x) * 1.5 + 1.0 }
#[inline(never)] #[target_feature(enable = "avx2")] unsafe fn far256(x: __m256i, y: &__m256i) -> __m256i { _mm256_xor_si256(_mm256_add_epi8(x, *y), _mm256_set1_epi16(77)) }
#[inline(never)] unsafe fn far128(x: __m128i, y: &__m128i) -> __m128i { _mm_xor_si128(_mm_add_epi8(x, *y), _mm_set1_epi16(77)) }
#[inline] #[target_feature(enable = "avx2")] unsafe fn w256(x: __m256i, y: __m256i) -> __m256i { _mm256_add_epi8(_mm256_slli_epi32::<3>(x), _mm256_xor_si256(x, y)) }
#[inline] #[target_feature(enable = "avx2")] unsafe fn m256(x: __m256i) -> u64 { _mm256_movemask_epi8(x) as u32 as u64 }
#[inline(never)] unsafe fn change(x: *mut u8, n: usize) { for i in 0..n { *x.add(i) = (*x.add(i)).wrapping_mul(3).wrapping_add(i as u8); } }
"""
# On arm64: the same names for NEON, vectors of 16 bytes only. What each does need not be what it does on x86-64: rustc has it as well.
ARM = """#![allow(unused, unsafe_op_in_unsafe_fn, unused_unsafe, non_camel_case_types)]
use std::arch::aarch64::*;
type __m128i = uint8x16_t;
macro_rules! two { ($($n:ident $f:ident $to:ident $from:ident)*) => { $( #[inline] unsafe fn $n(a: __m128i, b: __m128i) -> __m128i { $from($f($to(a), $to(b))) } )* } }
unsafe fn same(a: __m128i) -> __m128i { a }
two!(_mm_add_epi8 vaddq_u8 same same  _mm_sub_epi16 vsubq_u16 vreinterpretq_u16_u8 vreinterpretq_u8_u16  _mm_add_epi32 vaddq_u32 vreinterpretq_u32_u8 vreinterpretq_u8_u32
     _mm_sub_epi64 vsubq_u64 vreinterpretq_u64_u8 vreinterpretq_u8_u64  _mm_cmpeq_epi8 vceqq_u8 same same  _mm_cmpgt_epi16 vcgtq_u16 vreinterpretq_u16_u8 vreinterpretq_u8_u16
     _mm_max_epu8 vmaxq_u8 same same  _mm_min_epi16 vminq_u16 vreinterpretq_u16_u8 vreinterpretq_u8_u16  _mm_unpacklo_epi8 vzip1q_u8 same same
     _mm_unpackhi_epi16 vzip2q_u16 vreinterpretq_u16_u8 vreinterpretq_u8_u16  _mm_madd_epi16 vpaddq_u16 vreinterpretq_u16_u8 vreinterpretq_u8_u16
     _mm_mullo_epi16 vmulq_u16 vreinterpretq_u16_u8 vreinterpretq_u8_u16  _mm_packus_epi16 vuzp1q_u8 same same  _mm_adds_epu8 vqaddq_u8 same same  _mm_avg_epu8 vrhaddq_u8 same same
     _mm_sad_epu8 vabdq_u8 same same  _mm_and_si128 vandq_u8 same same  _mm_or_si128 vorrq_u8 same same  _mm_xor_si128 veorq_u8 same same  _mm_andnot_si128 vbicq_u8 same same);
#[inline] unsafe fn _mm_set1_epi8(x: i8) -> __m128i { vdupq_n_u8(x as u8) }
#[inline] unsafe fn _mm_set1_epi16(x: i16) -> __m128i { vreinterpretq_u8_u16(vdupq_n_u16(x as u16)) }
#[inline] unsafe fn _mm_set1_epi32(x: i32) -> __m128i { vreinterpretq_u8_u32(vdupq_n_u32(x as u32)) }
#[inline] unsafe fn _mm_shuffle_epi32<const N: i32>(a: __m128i) -> __m128i { if N & 1 == 0 { vextq_u8::<4>(a, a) } else { vrev64q_u8(a) } }
#[inline] unsafe fn _mm_slli_epi32<const N: i32>(a: __m128i) -> __m128i { vreinterpretq_u8_u32(vshlq_n_u32::<N>(vreinterpretq_u32_u8(a))) }
#[inline] unsafe fn _mm_loadu_si128(p: *const __m128i) -> __m128i { vld1q_u8(p.cast()) }
#[inline] unsafe fn _mm_storeu_si128(p: *mut __m128i, a: __m128i) { vst1q_u8(p.cast(), a) }
#[inline] unsafe fn _mm_movemask_epi8(a: __m128i) -> i32 { vaddlvq_u8(a) as i32 * 257 + vgetq_lane_u8::<3>(a) as i32 }
#[derive(Clone, Copy)] struct Pair128 { a: __m128i, n: u32, b: __m128i }
#[inline(never)] fn mix(x: u64) -> u64 { std::hint::black_box(x).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(23) }
#[inline(never)] fn float(x: f64) -> f64 { std::hint::black_box(x) * 1.5 + 1.0 }
#[inline(never)] unsafe fn far128(x: __m128i, y: &__m128i) -> __m128i { _mm_xor_si128(_mm_add_epi8(x, *y), _mm_set1_epi16(77)) }
#[inline(never)] unsafe fn change(x: *mut u8, n: usize) { for i in 0..n { *x.add(i) = (*x.add(i)).wrapping_mul(3).wrapping_add(i as u8); } }
"""
# On wasm the same, with `v128`.
WASM = """#![allow(unused, unsafe_op_in_unsafe_fn, unused_unsafe, non_camel_case_types)]
use std::arch::wasm32::*;
type __m128i = v128;
macro_rules! two { ($($n:ident $f:ident)*) => { $( #[inline] unsafe fn $n(a: v128, b: v128) -> v128 { $f(a, b) } )* } }
two!(_mm_add_epi8 u8x16_add  _mm_sub_epi16 u16x8_sub  _mm_add_epi32 u32x4_add  _mm_sub_epi64 u64x2_sub  _mm_cmpeq_epi8 u8x16_eq  _mm_cmpgt_epi16 i16x8_gt  _mm_max_epu8 u8x16_max
     _mm_min_epi16 i16x8_min  _mm_madd_epi16 i32x4_dot_i16x8  _mm_mullo_epi16 u16x8_mul  _mm_packus_epi16 u8x16_narrow_i16x8  _mm_adds_epu8 u8x16_add_sat  _mm_avg_epu8 u8x16_avgr
     _mm_sad_epu8 u8x16_sub_sat  _mm_and_si128 v128_and  _mm_or_si128 v128_or  _mm_xor_si128 v128_xor  _mm_andnot_si128 v128_andnot);
#[inline] unsafe fn _mm_unpacklo_epi8(a: v128, b: v128) -> v128 { u8x16_shuffle::<0, 16, 1, 17, 2, 18, 3, 19, 4, 20, 5, 21, 6, 22, 7, 23>(a, b) }
#[inline] unsafe fn _mm_unpackhi_epi16(a: v128, b: v128) -> v128 { u16x8_shuffle::<4, 12, 5, 13, 6, 14, 7, 15>(a, b) }
#[inline] unsafe fn _mm_set1_epi8(x: i8) -> v128 { i8x16_splat(x) }
#[inline] unsafe fn _mm_set1_epi16(x: i16) -> v128 { i16x8_splat(x) }
#[inline] unsafe fn _mm_set1_epi32(x: i32) -> v128 { i32x4_splat(x) }
#[inline] unsafe fn _mm_shuffle_epi32<const N: i32>(a: v128) -> v128 { if N & 1 == 0 { u32x4_shuffle::<3, 1, 0, 2>(a, a) } else { u8x16_swizzle(a, u8x16_splat(5)) } }
#[inline] unsafe fn _mm_slli_epi32<const N: i32>(a: v128) -> v128 { u32x4_shl(a, N as u32) }
#[inline] unsafe fn _mm_loadu_si128(p: *const v128) -> v128 { v128_load(p) }
#[inline] unsafe fn _mm_storeu_si128(p: *mut v128, a: v128) { v128_store(p, a) }
#[inline] unsafe fn _mm_movemask_epi8(a: v128) -> i32 { u8x16_bitmask(a) as i32 }
""" + ARM[ARM.index("#[derive(Clone, Copy)] struct Pair128"):]
IS_ARM = os.uname().machine in ("arm64", "aarch64")
IS_WASM = "--wasm" in sys.argv
IS_SMALL = IS_ARM or IS_WASM  # vectors of 16 bytes only
TARGET = ["--target", "wasm32-wasip1"] if IS_WASM else []
OPS = ["add_epi8", "sub_epi16", "add_epi32", "sub_epi64", "cmpeq_epi8", "cmpgt_epi16", "max_epu8", "min_epi16", "unpacklo_epi8", "unpackhi_epi16", "madd_epi16", "mullo_epi16",
       "packus_epi16", "adds_epu8", "avg_epu8", "sad_epu8"]


# Ends with 9 if the program at argv[1], run with the rest, has an instruction with the prefix of AVX (C4, C5) or AVX-512 (62) in its own code.
TRACER = r"""
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ptrace.h>
#include <sys/wait.h>
#include <sys/user.h>
#include <unistd.h>
#include <errno.h>
int main(int c, char **v) {
    pid_t p = fork();
    if (!p) { ptrace(PTRACE_TRACEME, 0, 0, 0); execv(v[1], v + 1); _exit(3); }
    int s; unsigned long lo = 0, hi = 0, n = 0; waitpid(p, &s, 0);
    char name[64], line[512]; snprintf(name, 64, "/proc/%d/maps", p); FILE *f = fopen(name, "r");
    while (fgets(line, 512, f)) { unsigned long a, b; char m[8]; if (sscanf(line, "%lx-%lx %7s", &a, &b, m) == 3 && strstr(line, v[1]) && m[2] == 'x') { if (!lo) lo = a; hi = b; } }
    fclose(f); if (!lo) return 4;
    for (;;) {
        struct user_regs_struct r; ptrace(PTRACE_GETREGS, p, 0, &r);
        if (r.rip >= lo && r.rip < hi) {
            errno = 0; unsigned char b = ptrace(PTRACE_PEEKTEXT, p, r.rip, 0) & 255; n++;
            if (b == 0xc4 || b == 0xc5 || b == 0x62) { fprintf(stderr, "AVX at %lx after %lu\n", r.rip - lo, n); kill(p, 9); return 9; }
        }
        if (ptrace(PTRACE_SINGLESTEP, p, 0, 0) < 0) return 5;
        waitpid(p, &s, 0);
        if (WIFEXITED(s)) return n < 100 ? 6 : WEXITSTATUS(s);
        if (WIFSIGNALED(s) || WIFSTOPPED(s) && WSTOPSIG(s) != 5) return 7;
    }
}
"""


class Fn:
    def __init__(self, chance, name, bits):
        self.r, self.name, self.bits = chance, name, bits
        self.p = "_mm256" if bits == 256 else "_mm"
        self.t = f"__m{bits}i"
        self.n = bits // 8
        self.count = chance.randint(2, 14)
        self.lines = []
        self.depth = 0
        self.asking = not IS_SMALL and chance.random() < 0.35
        self.plain = chance.random() < 0.3  # AVX without saying so, as in the generic code of memchr

    def v(self):
        return f"v{self.r.randrange(self.count)}"

    def logic(self, op):
        return f"{self.p}_{op}_si{self.bits}"

    def value(self):
        r = self.r
        k = r.randrange(16)
        p, b = self.p, self.bits
        if k < 6:
            return f"{p}_{r.choice(OPS)}({self.v()}, {self.v()})"
        if k == 6:
            return f"{self.logic(r.choice(['and', 'or', 'xor', 'andnot']))}({self.v()}, {self.v()})"
        if k == 7:
            return f"{p}_set1_epi{r.choice(['8(s as i8)', '16(s as i16)', '32(s as i32)'])}"
        if k == 8:
            return f"{p}_shuffle_epi32::<{r.randrange(256)}>({self.v()})"
        if k == 9:
            return f"{p}_slli_epi32::<{r.randrange(1, 31)}>({self.v()})"
        if k == 10:
            return self.v()
        if k == 11:
            return f"far{b}({self.v()}, &{self.v()})"
        if k == 12:
            return f"{self.logic('loadu')}(mem.as_ptr().add({r.randrange(32)}).cast())"
        if k == 13 and b == 256:
            return f"_mm256_permute2x128_si256::<{r.choice([1, 2, 3, 0x20, 0x31, 0x13])}>({self.v()}, {self.v()})"
        if k == 14 and b == 256:
            return f"_mm256_castsi128_si256(_mm256_extracti128_si256::<{r.randrange(2)}>({self.v()}))" if False else f"_mm256_broadcastsi128_si256(_mm256_extracti128_si256::<{r.randrange(2)}>({self.v()}))"
        return f"if s & {1 << r.randrange(8)} != 0 {{ {self.v()} }} else {{ {self.v()} }}"

    def say(self, line):
        self.lines.append("    " * (self.depth + 1) + line)

    def statement(self):
        r = self.r
        k = r.randrange(20)
        p, b, n = self.p, self.bits, self.n
        if k < 9:
            self.say(f"{self.v()} = {self.value()};")
        elif k == 9:
            self.say(f"s = s.wrapping_mul(31).wrapping_add({p}_movemask_epi8({self.v()}) as u32 as u64);")
        elif k == 10:
            self.say("s = mix(s);" if r.random() < 0.7 else "f = float(f); s ^= f.to_bits();")
        elif k == 11:
            v = self.v()
            self.say(f"*(&raw mut {v}).cast::<u{(w := r.choice([8, 16, 32, 64]))}>().add({r.randrange(n * 8 // w)}) ^= s as u{w};")
        elif k == 12:
            self.say(f"s ^= *(&raw const {self.v()}).cast::<u64>().add({r.randrange(n // 8)});")
        elif k == 13:
            self.say(f"{self.logic('storeu')}(mem.as_mut_ptr().add({r.randrange(32)}).cast(), {self.v()});")
        elif k == 14:
            v = self.v()
            self.say(f"change((&raw mut {v}).cast(), {n});")
        elif k == 15:
            i, j = r.randrange(3), r.randrange(3)
            self.say(f"l[{i}] = {self.v()}; {self.v()} = l[{j}];")
        elif k == 16:
            self.say(f"let q = Pair{b} {{ a: {self.v()}, n: s as u32, b: {self.v()} }}; {self.v()} = if s & 2 != 0 {{ q.a }} else {{ q.b }}; s ^= q.n as u64;")
        elif k == 17:
            self.say(f"if let Some(x) = o {{ {self.v()} = x; }} o = if s & 4 != 0 {{ Some({self.v()}) }} else {{ None }};")
        elif self.depth < 3:
            self.block()

    def block(self):
        r = self.r
        kind = r.randrange(3)
        self.say([f"for i in 0..{r.randint(1, 5)}u64 {{ s ^= i;", f"if s & {1 << r.randrange(8)} != 0 {{", f"let mut k = {r.randint(1, 4)}; while k != 0 {{ k -= 1; if s & 15 == 9 {{ s += 1; {r.choice(['continue', 'break'])}; }}"][kind])
        self.depth += 1
        for _ in range(r.randint(1, 7)):
            self.statement()
        self.depth -= 1
        if kind == 1 and r.random() < 0.6:
            self.say("} else {")
            self.depth += 1
            for _ in range(r.randint(1, 5)):
                self.statement()
            self.depth -= 1
        self.say("}")

    def asks(self):
        """A fn that has AVX only if `avx`: what it takes in there comes from fns that need it."""
        r = self.r
        self.bits, self.p, self.t, self.n = 128, "_mm", "__m128i", 16
        out = [f"unsafe fn {self.name}(mem: &mut [u8; 64], mut s: u64, avx: bool) -> u64 {{", "    let mut f = s as f64; let mut o: Option<__m128i> = None;",
               f"    let mut w: __m256i = std::mem::transmute([s as u8; 32]); let mut wo: Option<__m256i> = {r.choice(['None', 'Some(w)'])}; let mut u = w;"]
        out += [f"    let mut v{i} = _mm_loadu_si128(mem.as_ptr().add({r.randrange(32)}).cast());" for i in range(self.count)] + ["    let mut l = [v0; 3];"]
        for part in range(r.randint(2, 4)):
            for _ in range(r.randint(0, 5)):
                self.statement()
            out += self.lines
            self.lines = []
            loop = r.random() < 0.5
            wide = [r.choice(["w = w256(w, u);", "u = w256(u, _mm256_loadu_si256(mem.as_ptr().cast()));", "wo = Some(w256(u, w));", "if let Some(x) = wo { w = x; }", "s ^= m256(w);",
                              "s = mix(s);", "_mm256_storeu_si256(mem.as_mut_ptr().add(9).cast(), u);", "if s & 3 == 1 { u = w; }", f"v0 = _mm_add_epi8(v0, v{r.randrange(self.count)});", "w = far256(w, &u);"])
                    for _ in range(r.randint(1, 7))]
            if loop:
                out.append(f"    for i in 0..{r.randint(1, 4)}u64 {{ s = s.wrapping_add(i);")
            out.append("    if avx { " + " ".join(wide) + (" return s; " if r.random() < 0.15 else "") + "}" + r.choice(["", " else { s = s.rotate_left(3); }", " else { w = u; }", " else { wo = Some(u); }"]))
            if loop:
                out.append("    }")
        out += [f"    _mm_storeu_si128(mem.as_mut_ptr().cast(), v{i}); for x in &mem[..16] {{ s = s.wrapping_mul(131).wrapping_add(*x as u64); }}" for i in range(self.count)]
        out += ["    let e: [u64; 4] = std::mem::transmute(w); let q: [u64; 4] = std::mem::transmute(u); let z: [u64; 4] = std::mem::transmute(wo.unwrap_or(w));",
                "    for i in 0..4 { s = s.wrapping_mul(31).wrapping_add(e[i] ^ q[i].rotate_left(7) ^ z[i].rotate_left(9)); }", "    s\n}\n"]
        return "\n".join(out)

    def text(self):
        if self.asking:
            return self.asks()
        feature = '#[target_feature(enable = "avx2")] ' if self.bits == 256 and not self.plain else ""
        for _ in range(self.r.randint(6, 30)):
            self.statement()
        begin = "\n".join(f"    let mut v{i} = {self.logic('loadu')}(mem.as_ptr().add({self.r.randrange(32)}).cast());" for i in range(self.count))
        end = "\n".join(f"    {self.logic('storeu')}(mem.as_mut_ptr().cast(), v{i}); for x in &mem[..{self.n}] {{ s = s.wrapping_mul(131).wrapping_add(*x as u64); }}" for i in range(self.count))
        inline = self.r.choice(["", "#[inline(never)] ", "#[inline] "])
        return (f"{inline}{feature}unsafe fn {self.name}(mem: &mut [u8; 64], mut s: u64) -> u64 {{\n    let mut f = s as f64; let mut o: Option<{self.t}> = None;\n{begin}\n"
                f"    let mut l = [v0; 3];\n" + "\n".join(self.lines) + f"\n{end}\n    s\n}}\n")


def program(seed):
    chance = random.Random(seed)
    fns = [Fn(chance, f"f{i}", 128 if IS_SMALL else chance.choice([128, 256])) for i in range(6)]
    text = (WASM if IS_WASM else ARM if IS_ARM else HEAD) + "".join(f.text() for f in fns)
    calls = "\n".join(f"        let r = {f.name}(&mut mem, i.wrapping_mul({chance.getrandbits(32) | 1}){', avx' if f.asking else ''}); println!(\"{f.name} {{i}} {{r:x}}\");" for f in fns)
    only = "\n".join(f"        if !avx {{ s ^= {f.name}(&mut mem, 77, avx); }}" for f in fns if f.asking)
    return text + f"fn main() {{ unsafe {{\n    let avx = std::env::args().count() == 1; let mut s = 0u64;\n    let mut mem = [0u8; 64]; for i in 0..64 {{ mem[i] = (i * 37 + {seed % 251}) as u8; }}\n{only}\n    if !avx {{ println!(\"{{s:x}}\"); return; }}\n    for i in 1..12u64 {{\n{calls}\n    }}\n}} }}\n"


def outcome(command, source, folder, name):
    program_file = f"{folder}/{name}"
    made = subprocess.run([*command, *TARGET, "--edition", "2021", source, "-o", program_file], capture_output=True, text=True, timeout=120)
    if made.returncode:
        return "does not compile: " + made.stderr[:600]
    ran = subprocess.run([*(["wasmtime", "run"] if IS_WASM else []), program_file], capture_output=True, text=True, timeout=60)
    return ran.stdout + (f"exit {ran.returncode}: {ran.stderr[:300]}" if ran.returncode else "")


def one(compiler, seed, keep):
    with tempfile.TemporaryDirectory() as folder:
        folder = os.path.realpath(folder)  # the tracer looks for the program in /proc/PID/maps
        source = f"{folder}/main.rs"
        with open(source, "w") as f:
            f.write(program(seed))
        expected = outcome(["rustc", "-O", "-Awarnings", *(["-C", "target-feature=+simd128"] if IS_WASM else [])], source, folder, "rustc")
        if expected.startswith("does not"):
            return [f"{seed}: rustc {expected}"]
        wrong = []
        without = "" if IS_SMALL else subprocess.run([f"{folder}/rustc", "x"], capture_output=True, text=True).stdout
        for i, way in enumerate(w for w in WAYS if not (IS_SMALL and "target-cpu=x86-64-v3" in w)):
            found = outcome([compiler, *way], source, folder, f"ours{i}")
            # Slow, so for two ways only.
            if "avx: bool" in program(seed) and way in (WAYS[0], WAYS[3]) and not found.startswith("does not"):
                told = subprocess.run([TRACE, f"{folder}/ours{i}", "x"], capture_output=True, text=True, timeout=100)
                if told.returncode or told.stdout != without:
                    wrong.append(f"DIFF seed {seed} {' '.join(way)}: without AVX: {told.returncode} {told.stderr[:100]} {told.stdout[:60]!r} instead of {without[:60]!r}")
            if found != expected:
                first = next((f"{a!r} instead of {b!r}" for a, b in zip(found.splitlines() or [""], expected.splitlines()) if a != b), found[-300:])
                wrong.append(f"DIFF seed {seed} {' '.join(way)}: {first[:400]}")
        if wrong and keep:
            os.makedirs(keep, exist_ok=True)
            shutil.copy(source, f"{keep}/{seed}.rs")
        return wrong


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cc", required=True)
    parser.add_argument("-n", type=int, default=40)
    parser.add_argument("-s", type=int, default=1)
    parser.add_argument("-j", type=int, default=4)
    parser.add_argument("--keep")
    parser.add_argument("--wasm", action="store_true", help="programs for wasm32-wasip1, which wasmtime runs")
    parser.add_argument("--tmp")
    args = parser.parse_args()
    if not IS_SMALL and (sys.platform != "linux" or "avx2" not in open("/proc/cpuinfo").read()):
        return print("NOT RUN: vecfuzz: only on arm64, x86-64 Linux with AVX2, or with --wasm")
    compiler = os.path.abspath(args.cc)
    if args.tmp:
        tempfile.tempdir = os.path.abspath(args.tmp)
    global TRACE
    tools = tempfile.TemporaryDirectory()
    TRACE = f"{tools.name}/trace"
    with open(f"{TRACE}.c", "w") as f:
        f.write(TRACER)
    if not IS_SMALL:
        subprocess.run(["cc", "-O1", "-w", "-D_GNU_SOURCE", "-include", "signal.h", f"{TRACE}.c", "-o", TRACE], check=True)
    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        found = list(pool.map(lambda s: one(compiler, s, args.keep), range(args.s, args.s + args.n)))
    wrong = [w for l in found for w in l]
    print("\n".join(wrong[:20]))
    print(f"{found.count([])} programs ok, {args.n - found.count([])} bad")
    sys.exit(bool(wrong) or not found)


if __name__ == "__main__":
    main()

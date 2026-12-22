#!/usr/bin/env python3
"""libm.py RUST_CHECKOUT : writes core/src/lib/libm.rs, the functions on floats that our core has within it where the target has no libm, and `cbrt`,
which rustc takes from there on Linux too.
They are the files of rust-lang/libm in library/compiler-builtins/libm as they are, each in a module of its own, but for their tests and attributes,
and with the literals of `hf64!` written as decimal ones, which have the same bits. What they need around them is at the end of this file."""
import os, re, subprocess, sys
R = sys.argv[1]; D = f'{R}/library/compiler-builtins/libm'
FILES = '''acos acosf acosh acoshf asin asinf asinh asinhf atan atan2 atan2f atanf cbrt cbrtf cos cosf cosh coshf exp exp2 exp2f expf expm1 expm1f expo2 hypot hypotf
k_cos k_cosf k_expo2 k_expo2f k_sin k_sinf k_tan k_tanf log log10 log10f log1p log1pf log2 log2f logf pow powf rem_pio2 rem_pio2_large rem_pio2f sin sinf sinh sinhf
tan tanf tanh tanhf'''.split()
AROUND = r'''
    // Not from libm, or a shorter form of what is there for all types.
    macro_rules! force_eval { ($e:expr) => { let _ = $e; }; }
    macro_rules! i {
        ($array:expr, $index:expr) => { $array[$index] };
        ($array:expr, $index:expr, = , $rhs:expr) => { $array[$index] = $rhs; };
        ($array:expr, $index:expr, -= , $rhs:expr) => { $array[$index] -= $rhs; };
        ($array:expr, $index:expr, += , $rhs:expr) => { $array[$index] += $rhs; };
        ($array:expr, $index:expr, &= , $rhs:expr) => { $array[$index] &= $rhs; };
        ($array:expr, $index:expr, == , $rhs:expr) => { $array[$index] == $rhs };
    }
    macro_rules! select_implementation { ($($t:tt)*) => {}; }
    mod support {
        #[derive(Clone, Copy, PartialEq)] pub enum Round { Nearest, Negative, Positive, Zero }
        pub struct FpResult<T> { pub val: T }
        impl<T> FpResult<T> { #[inline] pub fn ok(val: T) -> Self { FpResult { val } } }
        #[inline] pub fn cold_path() {}
        pub trait Float: Copy { type Int; const SIG_BITS: u32; const EXP_SAT: u32; const EXP_BIAS: u32; const SIG_MASK: Self::Int; const SIGN_MASK: Self::Int; const EXP_MASK: Self::Int; fn fma(self, y: Self, z: Self) -> Self; fn abs(self) -> Self; }
        impl Float for f32 { type Int = u32; const SIG_BITS: u32 = 23; const EXP_SAT: u32 = 255; const EXP_BIAS: u32 = 127; const SIG_MASK: u32 = (1 << 23) - 1; const SIGN_MASK: u32 = 1 << 31; const EXP_MASK: u32 = 255 << 23; #[inline] fn fma(self, y: f32, z: f32) -> f32 { self.mul_add(y, z) } #[inline] fn abs(self) -> f32 { crate::intrinsics::fabs(self) } }
        impl Float for f64 { type Int = u64; const SIG_BITS: u32 = 52; const EXP_SAT: u32 = 2047; const EXP_BIAS: u32 = 1023; const SIG_MASK: u64 = (1 << 52) - 1; const SIGN_MASK: u64 = 1 << 63; const EXP_MASK: u64 = 2047 << 52; #[inline] fn fma(self, y: f64, z: f64) -> f64 { self.mul_add(y, z) } #[inline] fn abs(self) -> f64 { crate::intrinsics::fabs(self) } }
    }
    use support::Float;
    mod sqrt { #[inline] pub fn sqrt(x: f64) -> f64 { x.sqrt() } #[inline] pub fn sqrtf(x: f32) -> f32 { x.sqrt() } }
    use sqrt::{sqrt, sqrtf};
    #[inline] fn fabs(x: f64) -> f64 { x.abs() } #[inline] fn fabsf(x: f32) -> f32 { x.abs() } #[inline] fn floor(x: f64) -> f64 { x.floor() } #[inline] fn floorf(x: f32) -> f32 { x.floor() }
    #[inline] fn get_high_word(x: f64) -> u32 { (x.to_bits() >> 32) as u32 }
    #[inline] fn get_low_word(x: f64) -> u32 { x.to_bits() as u32 }
    #[inline] fn with_set_high_word(f: f64, hi: u32) -> f64 { f64::from_bits(f.to_bits() & 0xffff_ffff | (hi as u64) << 32) }
    #[inline] fn with_set_low_word(f: f64, lo: u32) -> f64 { f64::from_bits(f.to_bits() & 0xffff_ffff_0000_0000 | lo as u64) }
    #[inline] fn combine_words(hi: u32, lo: u32) -> f64 { f64::from_bits((hi as u64) << 32 | lo as u64) }
    macro_rules! scale { ($name:ident $t:ident $max:literal $sig:literal) => { pub(crate) fn $name(mut x: $t, mut n: i32) -> $t {
        let pow = |n: i32| $t::from_bits(((n + $max) as <$t as Float>::Int) << $sig);
        if n > $max { x *= pow($max); n -= $max; if n > $max { x *= pow($max); n -= $max; if n > $max { n = $max; } } }
        else if n < 1 - $max { let mul = pow(1 - $max) * pow($sig + 1); let add = $max - 1 - ($sig + 1); x *= mul; n += add; if n < 1 - $max { x *= mul; n += add; if n < 1 - $max { n = 1 - $max; } } }
        x * pow(n)
    } } }
    scale! { scalbn f64 1023 52 } scale! { scalbnf f32 127 23 }
'''
def lit(m):
    s = m[2]; v = float.fromhex(s); assert float(repr(v)) == v; return f'{v!r}_f{m[1]}'
rev = subprocess.run(['git', '-C', R, 'log', '-1', '--format=%H'], capture_output=True, text=True, check=True).stdout.strip()
lic = open(f'{D}/LICENSE.txt').read().split('-' * 78)[1].strip()
out = [f'// Written by tools/libm.py from library/compiler-builtins/libm of rust-lang/rust, commit {rev}. Do not edit.', '// rust-lang/libm as a whole is available for use under the MIT license (its LICENSE.txt, which also has the notices of its parts):', '//']
out += [('// ' + l).rstrip() for l in lic.split('\n')] + ['#[cfg(not(target_vendor = "apple"))]', 'pub(crate) mod libm {', AROUND.strip('\n')]
for f in FILES:
    s = open(f'{D}/src/math/{f}.rs').read()
    s = re.split(r'\n#\[(?:cfg\(test\)|test)\]\n', s)[0]
    s = re.sub(r'^\s*#\[(cfg_attr|allow|warn)\(.*\)\].*\n', '', s, flags=re.M)
    s = re.sub(r'^\s*//[/!].*\n', '', s, flags=re.M)
    s = re.sub(r'hf(32|64)!\("([^"]*)"\)', lit, s)
    s = re.sub(r' *#\[cfg\(debug_assertions\)\]\n(.*\n) *#\[cfg\(not\(debug_assertions\)\)\]\n.*\n', r'\1', s)
    assert '#[cfg(test)' not in s and 'hf64' not in s, f
    s = s.replace('crate::support::', 'super::support::').replace('use core::', 'use crate::')
    pub = sorted(set(re.findall(r'^pub(?:\(crate\))? (?:const )?fn (\w+)', s, flags=re.M)))
    c = [] if f in ('cbrt', 'cbrtf') else ['#[cfg(target_arch = "wasm32")]']
    out += c + [f'mod {f} {{', s.strip('\n'), '}'] + c + [f'pub(crate) use {f}::{{{", ".join(pub)}}};']
out.append('}')
open(sys.argv[2] if len(sys.argv) > 2 else os.path.dirname(os.path.abspath(__file__)) + '/../core/src/lib/libm.rs', 'w').write('\n'.join(out) + '\n')

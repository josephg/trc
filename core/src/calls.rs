//! How fns are called: ABIs, signatures of fn pointers, and which values can be called through the `Fn` traits.
use crate::{glob::*, lex::*};
use std::sync::atomic::Ordering::*;

/// The signature of a fn pointer: parameters, result, and as many `CABI` as this says: 1 `extern "C"`, 2 `unsafe`, 4
/// `...`, 8 for each step in `ABIS`, or a sum of these. The place of the result. Types of their own, though only two of
/// them differ for us, see `G::win_abi`.
pub const ABIS: [&str; 12] = [
    "C",
    "system",
    "cdecl",
    "sysv64",
    "efiapi",
    "C-unwind",
    "system-unwind",
    "cdecl-unwind",
    "sysv64-unwind",
    "win64",
    "win64-unwind",
    CUSTOM,
];
pub const CUSTOM: &str = "custom";
/// Others that rustc knows. Where they mean something here, `G::abi` has them.
const FOREIGN: [&str; 27] = [
    CUSTOM,
    "Swift",
    "aapcs",
    "aapcs-unwind",
    "avr-interrupt",
    "avr-non-blocking-interrupt",
    "cmse-nonsecure-call",
    "cmse-nonsecure-entry",
    "fastcall",
    "fastcall-unwind",
    "gpu-kernel",
    "msp430-interrupt",
    "ptx-kernel",
    "riscv-interrupt-m",
    "riscv-interrupt-s",
    "stdcall",
    "stdcall-unwind",
    "thiscall",
    "thiscall-unwind",
    "vectorcall",
    "vectorcall-unwind",
    "x86-interrupt",
    "sysv64",
    "sysv64-unwind",
    "win64",
    "win64-unwind",
    "efiapi",
];
pub const NOCALL: &str = "functions with the \"custom\" ABI cannot be called";
/// `extern ".." `, of the marks `m`.
pub fn abi_text(m: u8) -> String {
    if m & 1 == 0 {
        String::new()
    } else {
        format!("extern \"{}\" ", ABIS[m as usize >> 3])
    }
}
pub fn marks(l: &[Ty]) -> (usize, u8) {
    let m = l.iter().rev().take_while(|x| **x == t::CABI).count();
    (l.len() - 1 - m, m as u8)
}

impl G {
    /// Of a fn pointer: parameters, result, and is it `extern "C"`?
    pub fn ptr_sig(&self, l: Ty) -> (&[Ty], Ty, u8) {
        let l = self.tuple_of(l);
        let (n, m) = marks(l);
        (&l[..n], l[n], m)
    }
    /// For a call of a pointer to a C fn with signature `l`: what `cabi::callee` says. `rest`: the types of what is
    /// behind its parameters.
    pub fn ptr_csig(&self, l: Ty, rest: &[Ty]) -> Option<crate::cabi::CFn> {
        let (p, r, m) = self.ptr_sig(l);
        (m & 1 != 0)
            .then(|| ([p, rest].concat(), r, if m & 4 != 0 { p.len() as u32 } else { NONE }, self.win_abi(m as usize)))
    }
    /// Skips the name of an ABI. Is it C's? Else it is that of all fns.
    pub fn abi(&self, p: u32) -> (u32, bool) {
        let t = self.tok(p);
        // `$abi:literal`, `$abi:expr`.
        if t & 63 == k::NTO && self.tok(p + 1) & 63 == k::STR && t >> 6 == 2 {
            return (p + 3, self.abi(p + 1).1);
        }
        if t & 63 != k::STR {
            return (p, true);
        }
        let s = str_bytes(self.lit(t >> 6), 0);
        let (s, un) = match s.strip_suffix(b"-unwind") {
            Some(s) => (s, true),
            _ => (&s[..], false),
        };
        let x64 = self.target.arch == crate::target::Arch::X64;
        match s {
            b"C" | b"system" | b"cdecl" => {}
            b"efiapi" if !un && self.target.arch != crate::target::Arch::Wasm32 => {}
            b"sysv64" | b"win64" if x64 => {}
            b"custom" if !un && self.target.arch != crate::target::Arch::Wasm32 => self.customs.store(true, Relaxed),
            b"Rust" if !un => return (p + 1, false),
            // The arguments behind `self` are one tuple, passed like any other.
            b"rust-call" if !un => {
                self.needs(p, crate::mac::UNBOXED);
                return (p + 1, false);
            }
            // Of fns with a `link_name` that begins with `llvm.`, see `attr::llvm`.
            b"llvm-intrinsic" if !un => self.needs(p, crate::mac::LLVMI),
            b"unadjusted" if !un => self.needs(p, crate::mac::UNADJ),
            _ => self.no_abi(p),
        }
        (p + 1, true)
    }
    /// There is none for this target with the name at `p`.
    #[cold]
    fn no_abi(&self, p: u32) -> ! {
        let s = str_bytes(self.lit(self.tok(p) >> 6), 0);
        let s = String::from_utf8_lossy(&s);
        let x64 = self.target.arch == crate::target::Arch::X64;
        let feature = match &s[..] {
            "rust-cold" => "rust_cold_cc",
            "rust-preserve-none" => "rust_preserve_none_cc",
            "tail" => "rust_tail_cc",
            "vectorcall" | "vectorcall-unwind" if x64 => "abi_vectorcall",
            "x86-interrupt" if x64 => "abi_x86_interrupt",
            _ => "",
        };
        if feature != "" {
            fail(
                p,
                format!(
                    "{}the extern \"{s}\" ABI is experimental and subject to change",
                    if self.writes(feature) { "unsupported: " } else { "" }
                ),
            );
        }
        if FOREIGN.contains(&&s[..]) {
            fail(p, format!("\"{s}\" is not a supported ABI for the current target"));
        }
        fail(p, format!("invalid ABI: found `{s}`"))
    }
    /// Is the ABI with these marks, see `ABIS`, the calling convention of Windows on x86-64?
    pub fn win_abi(&self, m: usize) -> bool {
        m & !7 != 0
            && self.target.arch == crate::target::Arch::X64
            && matches!(ABIS[m >> 3], "efiapi" | "win64" | "win64-unwind")
    }
    /// `extern "custom"`: only assembly knows how to call it. Of the marks of a pointer.
    pub fn custom(m: usize) -> bool {
        m >> 3 == ABIS.len() - 1
    }
    /// For a call of `f`. Only one without parameters may be of this kind.
    pub fn no_custom(&self, f: &Func, p: u32) {
        if f.nparams == 0 && f.unsaf && f.ret == t::UNIT && Self::custom(self.fn_marks(f)) {
            fail(p, NOCALL);
        }
    }
    /// The same for the one at `p`, behind `extern`.
    #[inline]
    pub fn is_win(&self, p: u32) -> bool {
        self.target.arch == crate::target::Arch::X64
            && matches!(self.tok(p) & 63, k::STR | k::NTO)
            && self.win_abi(self.abi_no(p))
    }
    /// Is it an `extern "C-unwind"`?
    #[cold]
    pub fn lets_out(&self, mut q: u32) -> bool {
        while q != 0 && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        q != 0 && {
            let t = self.tok(q - 1);
            t & 63 == k::STR && str_bytes(self.lit(t >> 6), 0).ends_with(b"-unwind")
        }
    }
    /// 8 times the number in `ABIS` of the one at `p`, behind `extern`.
    #[cold]
    pub fn abi_no(&self, mut p: u32) -> usize {
        if self.tok(p) & 63 == k::NTO {
            p += 1;
        }
        if self.tok(p) & 63 != k::STR {
            return 0;
        }
        let s = str_bytes(self.lit(self.tok(p) >> 6), 0);
        8 * ABIS.iter().position(|x| x.as_bytes() == &s[..]).unwrap_or(0)
    }
    /// What `marks` has for a pointer to `f`.
    pub fn fn_marks(&self, f: &Func) -> usize {
        f.cabi as usize + 2 * f.unsaf as usize + 4 * f.vari as usize + if f.cabi { 8 * f.abi as usize } else { 0 }
    }
    /// The number in `ABIS` of the C fn with signature `sig`, for `Func::abi`. `last`: `sig` and the result for one
    /// that was declared before it. If nothing opens or closes a block between them, they are in the same one: so a
    /// block with thousands of fns is read once, and not from its start for each of them.
    #[cold]
    pub fn fn_abi(&self, sig: u32, body: u32, last: (u32, u8)) -> u8 {
        let mut q = sig;
        while q != 0 && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        if q == 0 {
            return 0;
        }
        let mut p = q - 1;
        if self.tok(p) & 63 == k::NTC {
            p -= 1;
        }
        if self.tok(p) == kw(s::EXTERN) || body != 0 && self.tok(p) & 63 != k::STR {
            return 0;
        }
        // In a block: that has it.
        if self.tok(p) & 63 != k::STR {
            let mut n = 0;
            loop {
                match self.tok(p) & 63 {
                    k::RC => n += 1,
                    k::LC if n == 0 => break,
                    k::LC => n -= 1,
                    _ => {}
                }
                if p == 0 {
                    return 0;
                }
                if p == last.0 && n == 0 {
                    return last.1;
                }
                p -= 1;
                // Before an expansion lies that of another crate. The block is where the macro was called.
                if p % (1 << crate::shared::PIECE) == (1 << crate::shared::PIECE) - 1
                    && self.win.no != 0
                    && !self.mine(p)
                {
                    if sig < crate::load::X0 {
                        return 0;
                    }
                    p = self.root(sig, crate::load::X0);
                    n = 0;
                }
            }
            p -= 1;
            if self.tok(p) & 63 == k::NTC {
                p -= 1;
            }
        }
        (self.abi_no(p) / 8) as u8
    }
    /// Is the fn whose name or parameters are at `q` an `extern "rust-call"`?
    #[cold]
    #[inline(never)]
    pub fn rust_call(&self, mut q: u32) -> bool {
        while q != 0 && self.tok(q) != kw(s::FN) {
            q -= 1;
        }
        q != 0 && {
            let t = self.tok(q - 1);
            t & 63 == k::STR && str_bytes(self.lit(t >> 6), 0) == b"rust-call"[..]
        }
    }
    /// `#[rustc_legacy_const_generics(..)]` of the fn with signature `q`: which arguments of a call are its constants.
    #[cold]
    #[inline(never)]
    pub fn legacy(&self, mut q: u32) -> Option<Vec<usize>> {
        while !matches!(self.tok(q) & 63, k::RC | k::SEMI) && q > 0 {
            if self.tok(q) & 63 == k::IDENT && self.name(self.tok(q) >> 6) == "rustc_legacy_const_generics" {
                let mut l = vec![];
                for q in q + 2..q + 1 + (self.tok(q + 1) >> 6) {
                    if self.tok(q) != k::COMMA {
                        l.push((self.tok(q) >> 6) as usize);
                    }
                }
                return Some(l);
            }
            q -= 1;
        }
        None
    }
    /// Is `t`, or what it refers to, a fn or a pointer to one by the convention of C, which has the `Fn` traits all the
    /// same?
    pub fn is_c(&self, t: Ty) -> bool {
        match self.tys[t as usize] {
            Tk::FnPtr(l, _) => self.ptr_sig(l).2 & 1 != 0,
            Tk::FnDef(f, _) => self.fns[f as usize].cabi,
            _ => false,
        }
    }
    /// How a value of concrete type `t` can be called through the `Fn` traits, which safe fns without `...` have: (kind
    /// as in `Clo`, parameters, result).
    pub fn callable(&self, t: Ty) -> Option<(u8, Ty, Ty)> {
        if mods(t) != 0 {
            let (k, i) = self.deref(t);
            let (c, p, r) = self.callable(i)?;
            return match k {
                REF if c == 3 => Some((3, p, r)),
                MUTREF if c >= 2 => Some((2, p, r)),
                _ => None,
            };
        }
        match self.tys[t as usize] {
            Tk::FnPtr(l, _) => {
                let (p, r, m) = self.ptr_sig(l);
                if m & 6 != 0 || self.no_size(r) {
                    return None;
                }
                Some((3, self.plist(p), r))
            }
            Tk::FnDef(f, a) => {
                let f = &self.fns[f as usize];
                if f.unsaf || f.vari {
                    return None;
                }
                let a = self.tuple_of(a);
                let l: Vec<Ty> = self
                    .tylist
                    .slice(f.params as usize, f.nparams as usize)
                    .iter()
                    .map(|t| self.subst(*t, a))
                    .collect();
                Some((3, self.plist(&l), self.subst(f.ret, a)))
            }
            Tk::Closure(c, _) if self.clos[c as usize].kind >= CORO => None,
            Tk::Closure(c, a) => {
                let c = &self.clos[c as usize];
                let a = self.tuple_of(a);
                Some((c.kind, self.subst(c.params, a), self.subst(c.ret, a)))
            }
            Tk::Dyn(..) => self.dyn_call(t),
            Tk::App(..) if self.is_box(t) => self.callable(self.boxed(t)),
            _ => None,
        }
    }
    /// Does a call of a value of type `t` also drop it?
    pub fn consumed(&self, t: Ty) -> bool {
        self.eaten(t) || self.lends(t)
    }
    /// Is that so because it can only be called once?
    pub fn eaten(&self, t: Ty) -> bool {
        mods(t) == 0
            && match self.tys[t as usize] {
                Tk::Closure(c, _) => self.clos[c as usize].kind == 1,
                Tk::App(..) if self.is_box(t) => self.callable(t).is_none_or(|x| x.0 == 1),
                Tk::App(..) | Tk::Struct(_) | Tk::Enum(_) => true,
                _ => false,
            }
    }
    /// Or because its future takes it along?
    pub fn lends(&self, t: Ty) -> bool {
        mods(t) == 0
            && match self.tys[t as usize] {
                Tk::Closure(c, _) => self.clos[c as usize].lends != 0,
                Tk::App(..) => self.is_box(t) && self.lends(self.boxed(t)),
                _ => false,
            }
    }
    /// The closure that future `t` may have to keep, and where: behind the address where it was when it was called.
    pub fn room(&self, t: Ty) -> Option<(Ty, u32)> {
        let (c, Tk::Closure(_, a)) = (self.coro(t)?.0, self.tys[t as usize]) else {
            unreachable!()
        };
        let c = self.clos[c as usize].lends;
        if c == 0 {
            return None;
        }
        let t = self.intern(Tk::Closure(c - 1, a));
        Some((t, up(self.pw as u64, self.layout(t).lg) as u32))
    }
    /// How the inherent method `f` takes `self`: 0 by value, else the kind of reference.
    #[inline]
    pub fn by(&self, f: &Func) -> u32 {
        let t = self.tylist[f.params as usize];
        if mods(t) == 0 || t == f.self_ty {
            0
        } else {
            self.deref(t).0
        }
    }
    /// Is the type of `self` other than `Self`, `&Self` and `&mut Self`?
    pub fn odd_self(&self, f: &Func) -> bool {
        let t = self.tylist[f.params as usize];
        t != f.self_ty
            && (mods(t) == 0 || {
                let (k, i) = self.deref(t);
                k > MUTREF || i != f.self_ty
            })
    }
    /// Is `t` the type of an async block? Its number and arguments.
    pub fn coro(&self, t: Ty) -> Option<(u32, Ty)> {
        if mods(t) != 0 {
            return None;
        }
        match self.tys[t as usize] {
            Tk::Closure(c, a) if self.clos[c as usize].kind >= CORO => Some((c, a)),
            _ => None,
        }
    }
}

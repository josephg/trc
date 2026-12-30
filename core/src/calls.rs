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
        if t.kind() == k::NTO && self.tok(p + 1).kind() == k::STR && t.payload() == 2 {
            return (p + 3, self.abi(p + 1).1);
        }
        if t.kind() != k::STR {
            return (p, true);
        }
        let s = str_bytes(self.lit(t.payload()), 0);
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
                self.needs(p, Feature::UnboxedClosures);
                return (p + 1, false);
            }
            // Of fns with a `link_name` that begins with `llvm.`, see `crate::linknames::llvm`.
            b"llvm-intrinsic" if !un => self.needs(p, Feature::LinkLlvmIntrinsics),
            b"unadjusted" if !un => self.needs(p, Feature::AbiUnadjusted),
            _ => self.no_abi(p),
        }
        (p + 1, true)
    }
    /// There is none for this target with the name at `p`.
    #[cold]
    fn no_abi(&self, p: u32) -> ! {
        let s = str_bytes(self.lit(self.tok(p).payload()), 0);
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
        if f.params.len() == 0 && f.unsaf && f.ret == t::UNIT && Self::custom(self.fn_marks(f)) {
            fail(p, NOCALL);
        }
    }
    /// The same for the one at `p`, behind `extern`.
    #[inline]
    pub fn is_win(&self, p: u32) -> bool {
        self.target.arch == crate::target::Arch::X64
            && matches!(self.tok(p).kind(), k::STR | k::NTO)
            && self.win_abi(self.abi_no(p))
    }
    /// Is it an `extern "C-unwind"`?
    #[cold]
    pub fn lets_out(&self, f: &Func) -> bool {
        self.fn_word(f).is_some_and(|word| {
            let t = self.tok(word - 1);
            t.kind() == k::STR && str_bytes(self.lit(t.payload()), 0).ends_with(b"-unwind")
        })
    }
    /// 8 times the number in `ABIS` of the one at `p`, behind `extern`.
    #[cold]
    pub fn abi_no(&self, mut p: u32) -> usize {
        if self.tok(p).kind() == k::NTO {
            p += 1;
        }
        if self.tok(p).kind() != k::STR {
            return 0;
        }
        let s = str_bytes(self.lit(self.tok(p).payload()), 0);
        8 * ABIS.iter().position(|x| x.as_bytes() == &s[..]).unwrap_or(0)
    }
    /// What `marks` has for a pointer to `f`.
    pub fn fn_marks(&self, f: &Func) -> usize {
        f.cabi as usize + 2 * f.unsaf as usize + 4 * f.vari as usize + if f.cabi { 8 * f.abi as usize } else { 0 }
    }
    /// The number in `ABIS` of the C fn with signature `sig`, for `Func::abi`. `block`: that of the `extern` block it
    /// is in, if it is in one.
    #[cold]
    pub fn fn_abi(&self, sig: u32, block: u8) -> u8 {
        let q = self.word_before(sig);
        if q == 0 {
            return 0;
        }
        let mut p = q - 1;
        if self.tok(p).kind() == k::NTC {
            p -= 1;
        }
        if self.tok(p).kind() == k::STR {
            (self.abi_no(p) / 8) as u8
        } else {
            block
        }
    }
    /// Is `f` an `extern "rust-call"`?
    #[cold]
    #[inline(never)]
    pub fn rust_call(&self, f: &Func) -> bool {
        self.fn_word(f).is_some_and(|word| {
            let t = self.tok(word - 1);
            t.kind() == k::STR && str_bytes(self.lit(t.payload()), 0) == b"rust-call"[..]
        })
    }
    /// `#[rustc_legacy_const_generics(..)]` of the fn with signature `q`: which arguments of a call are its constants.
    #[cold]
    #[inline(never)]
    pub fn legacy(&self, mut q: u32) -> Option<Vec<usize>> {
        while !matches!(self.tok(q).kind(), k::RC | k::SEMI) && q > 0 {
            if self.tok(q).kind() == k::IDENT && self.name(self.tok(q).payload()) == "rustc_legacy_const_generics" {
                let mut l = vec![];
                for q in q + 2..q + 1 + self.tok(q + 1).payload() {
                    if self.tok(q) != k::COMMA {
                        l.push(self.tok(q).payload() as usize);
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
        match self.tys[t] {
            Tk::FnPtr(l, _) => self.ptr_sig(l).2 & 1 != 0,
            Tk::FnDef(f, _) => self.fns[f].cabi,
            _ => false,
        }
    }
    /// How a value of concrete type `t` can be called through the `Fn` traits, which safe fns without `...` have: (by
    /// which of them, parameters, result).
    pub fn callable(&self, t: Ty) -> Option<(CallBy, Ty, Ty)> {
        if mods(t) != 0 {
            let (k, i) = self.deref(t);
            let (c, p, r) = self.callable(i)?;
            return match k {
                REF if c == CallBy::Fn => Some((c, p, r)),
                MUTREF if c >= CallBy::FnMut => Some((CallBy::FnMut, p, r)),
                _ => None,
            };
        }
        match self.tys[t] {
            Tk::FnPtr(l, _) => {
                let (p, r, m) = self.ptr_sig(l);
                if m & 6 != 0 || self.no_size(r) {
                    return None;
                }
                Some((CallBy::Fn, self.plist(p), r))
            }
            Tk::FnDef(f, a) => {
                let f = &self.fns[f];
                if f.unsaf || f.vari {
                    return None;
                }
                let a = self.tuple_of(a);
                let l: Vec<Ty> = self.list(f.params).iter().map(|t| self.subst(*t, a)).collect();
                Some((CallBy::Fn, self.plist(&l), self.subst(f.ret, a)))
            }
            Tk::Closure(c, _) if self.clos[c].kind.peek().is_block() => None,
            Tk::Closure(c, a) if let Some(whole) = self.clos[c].whole.get() => {
                self.callable(self.intern(Tk::Closure(whole, a)))
            }
            Tk::Closure(c, a) => {
                let c = &self.clos[c];
                let a = self.tuple_of(a);
                Some((c.kind.peek().call()?, self.subst(c.params.peek(), a), self.subst(c.ret.peek(), a)))
            }
            Tk::Dyn(..) => self.dyn_call(t),
            Tk::App(..) if self.is_box(t) => self.callable(self.boxed(t)),
            _ => None,
        }
    }
    /// Is it `AsyncFnOnce`, `AsyncFnMut` or `AsyncFn`?
    pub fn async_rank(&self, tr: TraitId) -> Option<CallBy> {
        match self.traits[tr].lang.get()? {
            La::ASYNC_ONCE => Some(CallBy::FnOnce),
            La::ASYNC_MUT => Some(CallBy::FnMut),
            La::ASYNC_FN => Some(CallBy::Fn),
            _ => None,
        }
    }
    /// How a value of type `t` has the traits `AsyncFn` without an impl, as fns and closures do whose result is a
    /// future: by which of them, what it takes, and what it gives if it is called by a trait of this rank.
    pub fn async_callable(&self, t: Ty, by: CallBy) -> Option<(CallBy, Ty, Ty)> {
        if mods(t) != 0 {
            return None;
        }
        match self.tys[t] {
            Tk::Closure(c, a) if self.clos[c].whole.get().is_some() && by != CallBy::FnOnce => {
                let (c, a) = (&self.clos[c], self.tuple_of(a));
                Some((c.kind.peek().call()?, self.subst(c.params.peek(), a), self.subst(c.ret.peek(), a)))
            }
            Tk::Closure(c, _) if self.clos[c].whole.get().is_some() => {
                let (_, takes, gives) = self.callable(t)?;
                Some((self.clos[c].kind.peek().call()?, takes, gives))
            }
            Tk::Closure(..) | Tk::FnDef(..) | Tk::FnPtr(..) => {
                let (is, takes, gives) = self.callable(t)?;
                self.holds(self.lang_trait(La::FUTURE)?.into(), gives, 0)
                    .then_some((is, takes, gives))
            }
            _ => None,
        }
    }
    /// What a call by trait `tr` gives, one of the `AsyncFn` traits, if `args`, a type and what it takes, have that
    /// without an impl.
    pub fn called_async(&self, tr: TraitId, args: Ty) -> Option<Ty> {
        let by = self.async_rank(tr)?;
        let (t, takes) = self.pair(args);
        let (is, own, gives) = self.async_callable(t, by)?;
        (is >= by && own == takes).then_some(gives)
    }
    /// The type that a value of type `t` is taken for if it is called by value or by a trait `Fn`: see `Clo::whole`.
    pub fn whole_closure(&self, t: Ty) -> Ty {
        match self.itself(t) {
            Some(Tk::Closure(c, a)) if mods(t) == 0 => match self.clos[c].whole.get() {
                Some(whole) => self.intern(Tk::Closure(whole, a)),
                None => t,
            },
            _ => t,
        }
    }
    /// The method that stands between the call of a value of type `t`, by the trait `by`, and the fn that this value is
    /// or leads to: `call_once`, `call_mut` or `call` in core. rustc has code of its own for it, so a fn with
    /// `#[track_caller]` sees its declaration as the place of the caller. Through a reference it is the method of what
    /// that leads to.
    #[cold]
    pub fn place_of_method(&self, mut t: Ty, mut by: CallBy) -> u32 {
        while mods(t) != 0 {
            let (kind, inner) = self.deref(t);
            by = if kind == MUTREF { CallBy::FnMut } else { CallBy::Fn };
            t = inner;
        }
        self.fn_start(&self.fns[self.traits[by.trait_id()].f0])
    }
    /// Is `t` a fn with `#[track_caller]`, or a reference to one?
    pub fn asks_for_caller(&self, mut t: Ty) -> bool {
        while mods(t) != 0 {
            t = self.deref(t).1;
        }
        matches!(self.itself(t), Some(Tk::FnDef(f, _)) if self.fns[f].track)
    }
    /// Does a call of a value of type `t` also drop it?
    pub fn consumed(&self, t: Ty) -> bool {
        self.eaten(t) || self.lends(t)
    }
    /// Is that so because it can only be called once?
    pub fn eaten(&self, t: Ty) -> bool {
        mods(t) == 0
            && match self.tys[t] {
                Tk::Closure(c, _) => self.clos[c].kind.peek() == CloKind::FnOnce,
                Tk::App(..) if self.is_box(t) => self.callable(t).is_none_or(|x| x.0 == CallBy::FnOnce),
                Tk::App(..) | Tk::Struct(_) | Tk::Enum(_) => true,
                Tk::Dyn(..) => self.callable(t).is_some_and(|x| x.0 == CallBy::FnOnce),
                _ => false,
            }
    }
    /// Or because its future takes it along?
    pub fn lends(&self, t: Ty) -> bool {
        mods(t) == 0
            && match self.tys[t] {
                Tk::Closure(c, _) => self.clos[c].is_lending(),
                Tk::App(..) => self.is_box(t) && self.lends(self.boxed(t)),
                _ => false,
            }
    }
    /// The closure that future `t` may have to keep, and where: behind the address where it was when it was called.
    pub fn room(&self, t: Ty) -> Option<(Ty, u32)> {
        let (c, Tk::Closure(_, a)) = (self.coro(t)?.0, self.tys[t]) else {
            unreachable!()
        };
        let t = self.intern(Tk::Closure(self.clos[c].lent.get()?, a));
        Some((t, up(self.pw as u64, self.layout(t).lg) as u32))
    }
    /// The type of the first parameter of `f`, which has one, `self` for example. A fn whose signature cannot be read
    /// has
    /// none: it is taken to have `&Self`, so that a call of it is found and says no more than what is wrong there.
    #[inline]
    pub fn first_param(&self, f: &Func) -> Ty {
        self.list(f.params).first().copied().unwrap_or(t::PARAM0.with_pointer(REF))
    }
    /// How the inherent method `f` takes `self`: 0 by value, else the kind of reference.
    #[inline]
    pub fn by(&self, f: &Func) -> u32 {
        let t = self.first_param(f);
        if mods(t) == 0 || t == f.self_ty {
            0
        } else {
            self.deref(t).0
        }
    }
    /// Is the type of `self` other than `Self`, `&Self` and `&mut Self`?
    pub fn odd_self(&self, f: &Func) -> bool {
        let t = self.first_param(f);
        t != f.self_ty
            && (mods(t) == 0 || {
                let (k, i) = self.deref(t);
                k > MUTREF || i != f.self_ty
            })
    }
    /// Is `t` the type of an async block? Its number and arguments.
    pub fn coro(&self, t: Ty) -> Option<(CloId, Ty)> {
        if mods(t) != 0 {
            return None;
        }
        match self.tys[t] {
            Tk::Closure(c, a) if self.clos[c].kind.peek().is_block() => Some((c, a)),
            _ => None,
        }
    }
}

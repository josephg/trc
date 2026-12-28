//! `asm!` in a body: `builtin # asm(..)`, which the macro of the library makes. The operands are read, get registers,
//! and the text becomes code at once. Values go through a block of memory: it is filled first, then there is a call of
//! the intrinsic `asm_(block, code)`, for which `Emit::simd` puts the code between loads and stores of the registers,
//! and after it the places take what came out. So for all passes in between it is a call that knows the address of the
//! block.
use super::*;
use crate::{
    asm::{assemble, Assembled, Class},
    target::Arch,
};

/// An operand: its name, class, register if one was named, type (`NONE`: nothing), value of the constant, where it
/// goes.
struct Op {
    tk: u32,
    name: Option<u32>,
    class: Class,
    reg: Option<u32>,
    ins: bool,
    out: bool,
    late: bool,
    ty: Ty,
    val: Option<i128>,
    to: Option<E>,
    used: bool,
    at: u32,
    named: bool,
    /// What is known only when the code is made: a constant of a generic fn or the address of a `sym`, and its number.
    later: Option<(Ref, usize)>,
}
/// A `global_asm!` with several names: the first of the fns that stand for it, which has the code, and where in that
/// the labels are.
#[derive(Clone)]
pub struct Entries {
    first: FnId,
    at: std::sync::Arc<std::collections::HashMap<String, u32>>,
}
/// What `options` may say.
const OPTIONS: [&str; 9] =
    ["pure", "nomem", "readonly", "preserves_flags", "noreturn", "nostack", "att_syntax", "raw", "may_unwind"];
const PURE: u32 = 1;
const NOMEM: u32 = 2;
const READONLY: u32 = 4;
const NORETURN: u32 = 16;
const ATT: u32 = 64;
const RAW: u32 = 128;
const UNWIND: u32 = 256;

/// The label for block `i` of an `asm!`.
fn way(i: usize) -> String {
    format!(".Lway{i}")
}
/// 0: a general register, 1: a vector, 2: one of 256 bits, 3: one of 512 bits, 4: a mask.
fn bank(c: Class) -> u32 {
    match c {
        Class::Reg | Class::Byte | Class::Abcd => 0,
        Class::Ymm => 2,
        Class::Zmm => 3,
        Class::Mask => 4,
        _ => 1,
    }
}

impl Fx<'_> {
    #[cold]
    #[inline(never)]
    pub(super) fn asm(&mut self, naked: bool) -> E {
        let g = self.g;
        let tk = self.p;
        let t = g.target;
        let slot = crate::asm::slot(t, t.arch == Arch::X64 && self.asm_whole(tk));
        // `global_asm!`, in a fn of its own that nobody calls: what no symbol leads to does nothing, and directives
        // that make one are not there.
        let (global, me) = if g.name(self.t().payload()) == "global_asm" {
            (true, "global_asm")
        } else {
            (false, "naked_asm")
        };
        if !naked {
            self.risky("use of inline assembly", tk);
        } else if !global
            && (self.cur.is_none() || g.own(tk) && !g.nakeds.lock().unwrap().contains(&g.fns[self.cur.unwrap()].body()))
        {
            fail(tk, "the `naked_asm!` macro can only be used in functions marked with `#[unsafe(naked)]`");
        }
        if self.cmode || self.kctx {
            self.err("inline assembly is not allowed in constant functions");
        }
        if !matches!(t.arch, Arch::Arm64 | Arch::X64) {
            self.err("unsupported: `asm!` for this target");
        }
        if let Some(e) = self.asm_entry(tk) {
            return e;
        }
        self.p += 1;
        let end = self.p + self.t().payload();
        self.p += 1;
        let ns = std::mem::replace(&mut self.nostruct, false);
        // The texts, one below the other.
        let mut text = vec![];
        if self.p == end {
            self.err("requires at least a template string argument");
        }
        self.x.module = self.module;
        self.x.live = self.scope[g.nsym.peek()];
        let mut first = true;
        while self.p < end && (first || self.asm_string(self.behind_attrs())) {
            first = false;
            if self.asm_gone(end) {
                continue;
            }
            if !text.is_empty() {
                text.push(b'\n');
            }
            self.p = self.x.piece(self.p, false, &mut text);
            if text.is_empty() {
                text.push(b'\n');
            }
            if self.p != end {
                self.want(k::COMMA, "`,`");
            }
        }
        let text = String::from_utf8_lossy(&text).to_string();
        let commas = {
            let (mut q, mut n) = (self.p, 1);
            while q < end {
                let t = g.tok(q);
                if matches!(t.kind(), k::LP | k::LB | k::LC) {
                    q += t.payload();
                } else if t == k::COMMA {
                    n += 1;
                }
                q += 1;
            }
            n
        };
        // One for each, and one to save the register in.
        let block = self.memlocal(g.intern(Tk::Array(t::U128, Len::of((2 * (commas + 1) * (slot / 16)).max(1)))));
        // Where the blocks of `label` are.
        let mut blocks: Vec<u32> = vec![];
        let (mut ops, mut opts, mut abi): (Vec<Op>, u32, bool) = (vec![], 0, false);
        while self.p < end {
            if self.asm_gone(end) {
                continue;
            }
            let at = self.p;
            let mut name = None;
            if self.t().kind() == k::IDENT && self.peek(1) == k::EQ {
                name = Some(self.t().payload());
                if ops.iter().any(|o| o.name == name) {
                    self.err(format!("duplicate argument named `{}`", g.name(self.t().payload())));
                }
                self.p += 2;
            }
            let w = if matches!(self.t().kind(), k::IDENT | k::KW) {
                g.name(self.t().payload())
            } else {
                ""
            };
            self.p += 1;
            match w {
                "options" | "clobber_abi"
                    if self.t().kind() == k::LP && name.is_none() && !(naked && w != "options") =>
                {
                    let e = self.p + self.t().payload();
                    self.p += 1;
                    if self.p == e && w != "options" {
                        self.err("at least one abi must be provided as an argument to `clobber_abi`");
                    }
                    while self.p < e {
                        if w == "options" {
                            let n = if matches!(self.t().kind(), k::IDENT | k::KW) {
                                g.name(self.t().payload())
                            } else {
                                ""
                            };
                            let Some(i) = OPTIONS.iter().position(|x| *x == n) else {
                                self.err(
                                    "expected one of `att_syntax`, `may_unwind`, `nomem`, `noreturn`, `nostack`, \
                                    `preserves_flags`, `pure`, `raw`, or `readonly`",
                                )
                            };
                            if opts >> i & 1 != 0 {
                                self.err(format!("the `{n}` option was already provided"));
                            }
                            opts |= 1 << i;
                            if naked && opts & !(ATT | RAW) != 0 {
                                self.err(format!("the `{n}` option cannot be used with `{me}!`"));
                            }
                            self.p += 1;
                        } else {
                            let mut s = vec![];
                            let q = self.p;
                            self.p = self.x.piece(self.p, false, &mut s);
                            if !(matches!(&s[..], b"C" | b"system" | b"efiapi")
                                || matches!(&s[..], b"win64" | b"sysv64") && g.target.arch == crate::target::Arch::X64)
                            {
                                fail(q, "invalid ABI for `clobber_abi`");
                            }
                            abi = true;
                        }
                        if self.p != e {
                            self.want(k::COMMA, "`,`");
                        }
                    }
                    self.p = e + 1;
                }
                "in" | "out" | "lateout" | "inout" | "inlateout" | "label" | "clobber_abi" if naked => {
                    fail(at, format!("the `{w}` operand cannot be used with `{me}!`"))
                }
                "in" | "out" | "lateout" | "inout" | "inlateout" => {
                    let mut o = Op {
                        tk: at,
                        name,
                        class: Class::Reg,
                        reg: None,
                        ins: w.starts_with("in"),
                        out: w.ends_with("out"),
                        late: w.ends_with("lateout"),
                        ty: Ty::NONE,
                        val: None,
                        to: None,
                        used: false,
                        at: ops.len() as u32 * slot,
                        named: false,
                        later: None,
                    };
                    if self.t().kind() != k::LP {
                        self.err("expected `(`");
                    }
                    let e = self.p + self.t().payload();
                    self.p += 1;
                    let q = self.p;
                    if self.asm_string(self.p) {
                        if name.is_some() {
                            fail(at, "explicit register arguments cannot have names");
                        }
                        let mut s = vec![];
                        self.p = self.x.piece(self.p, false, &mut s);
                        match crate::asm::register(t, &String::from_utf8_lossy(&s)) {
                            Ok((c, r)) => {
                                o.class = c;
                                o.reg = Some(r);
                                o.named = true;
                            }
                            Err(m) => fail(q, m),
                        }
                    } else {
                        let n = if matches!(self.t().kind(), k::IDENT) {
                            g.name(self.t().payload())
                        } else {
                            ""
                        };
                        let Some(c) = crate::asm::class(t, n) else {
                            self.err(format!("invalid register class `{n}`: unknown register class"))
                        };
                        o.class = c;
                        self.p += 1;
                    }
                    if self.p != e {
                        self.err("expected `)`");
                    }
                    self.p = e + 1;
                    if o.ins {
                        if self.t() == kw(s::UNDERSCORE) {
                            self.err("_ cannot be used for input operands");
                        }
                        let q = self.p;
                        let v = self.expr(Ty::NONE, ND);
                        let v = if matches!(self.lk_any(v.ty()), Lt::FnDef(..)) {
                            self.reify(v)
                        } else {
                            v
                        };
                        // `inout(reg) x` is both.
                        if o.out && self.t() != k::FATARROW {
                            if self.tl_on {
                                self.tl.take_as(trail::K::Change);
                            }
                            let v = self.own(v);
                            self.asm_place(v, q);
                            o.to = Some(v);
                        }
                        o.ty = self.asm_type(v.ty(), o.class, q, true);
                        self.put(Dst { p: block.p, off: o.at }, v);
                        if o.out && self.t() == k::FATARROW {
                            self.p += 1;
                            if self.t() == kw(s::UNDERSCORE) {
                                self.p += 1;
                            } else {
                                let q = self.p;
                                let v = self.expr(Ty::NONE, ND);
                                if self.tl_on {
                                    self.tl.take_as(trail::K::Set);
                                }
                                let v = self.own(v);
                                self.asm_place(v, q);
                                let ty = self.asm_type(v.ty(), o.class, q, false);
                                if !self.asm_like(o.ty, ty) {
                                    let m = format!(
                                        "incompatible types for asm inout argument: `{}` and `{}`",
                                        self.tn(o.ty),
                                        self.tn(ty)
                                    );
                                    fail(q, m);
                                }
                                o.to = Some(v);
                            }
                        }
                    } else if self.t() == kw(s::UNDERSCORE) {
                        self.p += 1;
                    } else {
                        let q = self.p;
                        let v = self.expr(Ty::NONE, ND);
                        if self.tl_on {
                            self.tl.take_as(trail::K::Set);
                        }
                        let v = self.own(v);
                        self.asm_place(v, q);
                        o.ty = self.asm_type(v.ty(), o.class, q, false);
                        o.to = Some(v);
                    }
                    ops.push(o);
                }
                "const" => {
                    let q = self.p;
                    let mut o = Op {
                        tk: at,
                        name,
                        class: Class::Const,
                        reg: None,
                        ins: false,
                        out: false,
                        late: false,
                        ty: Ty::NONE,
                        val: None,
                        to: None,
                        used: false,
                        at: 0,
                        named: false,
                        later: None,
                    };
                    if g.tok(q) == k::AND && matches!(g.tok(q + 1).kind(), k::INT | k::INTBIG | k::FLOAT) {
                        fail(q, "using pointers in asm `const` operand is experimental");
                    }
                    let (mut p, mut d) = (q, 0);
                    // Does it name a parameter of the fn? Then there is no value yet.
                    if self.gener {
                        while p < end && (d < p || g.tok(p) != k::COMMA) {
                            let t = g.tok(p);
                            if matches!(t.kind(), k::LP | k::LB | k::LC) {
                                d = d.max(p + t.payload());
                            }
                            o.used |= t.kind() == k::IDENT && self.psc.iter().any(|x| x.0 == t.payload())
                                || t == kw(s::SELFTY);
                            p += 1;
                        }
                    }
                    if std::mem::take(&mut o.used) {
                        self.whole = true;
                        let v = self.apart(Ty::NONE, true);
                        o.ty = self.norm(v.ty(), false);
                        let r = self.s(v);
                        o.later = Some((r, 0));
                    } else {
                        let (ty, v) = self.const_num(Ty::NONE, false);
                        (o.ty, o.val) = (ty, Some(v));
                    }
                    if o.ty != t::NEVER && !is_int(o.ty) && !matches!(self.lk_any(o.ty), Lt::IntVar) {
                        let pointer =
                            mods(o.ty) != 0 || matches!(self.lk_any(o.ty), Lt::FnDef(..) | Lt::FnPtr(..) | Lt::Ptr(_));
                        fail(
                            q,
                            if pointer && !self.is_fat(o.ty) {
                                "using pointers in asm `const` operand is experimental"
                            } else {
                                "invalid type for `const` operand"
                            },
                        );
                    }
                    ops.push(o);
                }
                "sym" => {
                    let q = self.p;
                    let v = self.expr(Ty::NONE, ND);
                    if let Lt::FnDef(f, _) = self.lk_any(v.ty()) {
                        // rustc writes the name into the assembly, where a linker does not find it then.
                        let x = &g.fns[f];
                        let n = match g.meant(f).filter(|_| !x.has_body()) {
                            Some(own) => g.export_name(own),
                            None => g.link_name(x),
                        };
                        if n.contains([';', '#', ']', ' ']) {
                            fail(q, format!("linking failed: the name `{n}` cannot be used in assembly"));
                        }
                    }
                    let r = if matches!(self.lk_any(v.ty()), Lt::FnDef(..)) {
                        let v = self.reify(v);
                        self.s(v)
                    } else {
                        match v.v() {
                            L(r, 0) if rk(r) == OBJ => r,
                            L(..) => fail(q, "unsupported: this static as `sym` operand"),
                            _ => fail(q, "invalid `sym` operand"),
                        }
                    };
                    ops.push(Op {
                        tk: at,
                        name,
                        class: Class::Const,
                        reg: None,
                        ins: false,
                        out: false,
                        late: false,
                        ty: Ty::NONE,
                        val: None,
                        to: None,
                        used: false,
                        at: 0,
                        named: false,
                        later: Some((r, 0)),
                    });
                }
                "label" => {
                    if self.t().kind() != k::LC {
                        self.err("expected `{`");
                    }
                    ops.push(Op {
                        tk: at,
                        name,
                        class: Class::Label,
                        reg: None,
                        ins: false,
                        out: false,
                        late: false,
                        ty: Ty::NONE,
                        val: Some(blocks.len() as i128),
                        to: None,
                        used: false,
                        at: 0,
                        named: false,
                        later: None,
                    });
                    blocks.push(self.p);
                    self.p += self.t().payload() + 1;
                }
                _ => {
                    self.p = at;
                    self.err(
                        "expected one of `clobber_abi`, `const`, `in`, `inlateout`, `inout`, `label`, `lateout`, \
                        `options`, `out`, or `sym`",
                    )
                }
            }
            if self.p != end {
                self.want(k::COMMA, "`,`");
            }
        }
        self.p = end + 1;
        self.nostruct = ns;
        if naked {
            opts |= NORETURN;
            self.b.lib |= crate::pre::NAKED;
        }
        let has = |x: u32| opts & x != 0;
        if has(NOMEM) && has(READONLY) {
            fail(tk, "the `nomem` and `readonly` options are mutually exclusive");
        }
        if has(PURE) && has(NORETURN) {
            fail(tk, "the `pure` and `noreturn` options are mutually exclusive");
        }
        if has(PURE) && !has(NOMEM | READONLY) {
            fail(tk, "the `pure` option must be combined with either `nomem` or `readonly`");
        }
        let outs = ops.iter().any(|o| o.to.is_some());
        if has(PURE) && !outs {
            fail(tk, "asm with the `pure` option must have at least one output");
        }
        if has(NORETURN) && outs && blocks.is_empty() {
            fail(tk, "asm outputs are not allowed with the `noreturn` option");
        }
        if has(UNWIND) && !blocks.is_empty() {
            fail(tk, "asm labels are not allowed with the `may_unwind` option");
        }
        if outs && !blocks.is_empty() && !g.feature("asm_goto_with_outputs") {
            fail(tk, "using both label and output operands for inline assembly is unstable");
        }
        if has(UNWIND) {
            fail(
                tk,
                if g.feature("asm_unwind") {
                    "unsupported: `may_unwind` in `asm!`"
                } else {
                    "the `may_unwind` option is unstable"
                },
            );
        }
        if abi && ops.iter().any(|o| o.out && o.reg.is_none()) {
            fail(tk, "asm with `clobber_abi` must specify explicit registers for outputs");
        }
        // One more tells which of the blocks is next.
        if !blocks.is_empty() {
            ops.push(Op {
                tk,
                name: None,
                class: Class::Reg,
                reg: None,
                ins: false,
                out: true,
                late: true,
                ty: t::U64,
                val: None,
                to: None,
                used: true,
                at: ops.len() as u32 * slot,
                named: true,
                later: None,
            });
        }
        self.asm_registers(&mut ops);
        let att = has(ATT) && t.arch == crate::target::Arch::X64;
        let text = if global { self.asm_labels(text, &mut ops) } else { text };
        let text = if has(RAW) {
            text
        } else {
            self.asm_text(tk, &text, &mut ops, att)
        };
        let text = if att {
            crate::asm::from_att(t, &text).unwrap_or_else(|m| {
                fail(
                    tk,
                    if m.starts_with("unsupported") {
                        m
                    } else {
                        format!("in `asm!`: {m}")
                    },
                )
            })
        } else {
            text
        };
        let text = if text.contains(".pushsection") {
            self.asm_sections(tk, &text)
        } else {
            text
        };
        let text = if blocks.is_empty() {
            text
        } else {
            self.asm_ways(text, ops.last().unwrap().reg.unwrap(), blocks.len())
        };
        if let Some(o) = ops.iter().find(|o| !o.used && !o.named) {
            fail(
                o.tk,
                if o.name.is_some() {
                    "named argument never used"
                } else {
                    "argument never used"
                },
            );
        }
        if self.dead {
            return if has(NORETURN) { Self::never() } else { Self::unit() };
        }
        let later: Vec<Ref> = {
            let mut l: Vec<_> = ops.iter().filter_map(|o| o.later.filter(|_| o.used)).collect();
            l.sort_by_key(|l| l.1);
            l.iter().map(|l| l.0).collect()
        };
        // With those that come later the text is kept, but what else is wrong in it is said now.
        let made = if later.is_empty() {
            assemble(t, &text)
        } else {
            let known = |i: usize| {
                (self
                    .b
                    .insts
                    .get(ri(later[i]))
                    .is_none_or(|x| rk(later[i]) != TMP || x.op != op::FNADDR)
                    && rk(later[i]) != OBJ)
                    .then_some(1)
            };
            crate::asm::late(t, &text, &known).map(|made| Assembled { code: text.into_bytes(), ..made })
        };
        let made = made.unwrap_or_else(|m| {
            fail(
                tk,
                if m.starts_with("unsupported") {
                    m
                } else {
                    format!("in `asm!`: {m}")
                },
            )
        });
        // The registers to load, to store, and to keep: each with its place.
        let one = |o: &Op| o.reg.unwrap() | bank(o.class) << 8 | o.at << 16; // Register, class, place.
        let mut lists: [Vec<u32>; 3] = Default::default();
        for (i, o) in ops.iter().enumerate() {
            let Some(r) = o.reg.filter(|_| o.class != Class::Clobber) else {
                continue;
            };
            if o.ins {
                lists[0].push(one(o) | self.narrow(o.ty) << 12);
            }
            if o.to.is_some() || !blocks.is_empty() && i == ops.len() - 1 {
                // Which instruction moves a mask depends on its size.
                let size = if o.class == Class::Mask { self.narrow(o.ty) } else { 0 };
                lists[1].push(one(o) | size << 12);
            }
            if o.out && crate::asm::kept(t, o.class, r) && !(has(NORETURN) && blocks.is_empty()) {
                lists[2].push(r | bank(o.class) << 8 | (ops.len() + i) as u32 * slot << 16);
            }
        }
        if global && ops.is_empty() && made.entries.len() > 1 && t.arch == Arch::X64 {
            let entries = Entries { first: self.asm_first(), at: made.entries.into() };
            g.entries.lock().unwrap().insert(tk, entries);
            if let Some(e) = self.asm_entry(tk) {
                return e;
            }
        }
        self.asm_call(tk, &lists, &later, made.align, &made.code, block);
        if has(NORETURN) && blocks.is_empty() {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
            (self.dead, self.div) = (true, true);
            return Self::never();
        }
        for o in &ops {
            if let Some(pl) = o.to {
                let v = if self.is_var(pl.ty()) {
                    E::new(pl.ty(), M(block.p, o.at))
                } else {
                    self.rv(E::new(pl.ty(), L(block.p, o.at)))
                };
                let path = if self.dr { self.path_at(pl) } else { NONE };
                self.assign(pl, v);
                if self.dr {
                    self.filled(path);
                }
            }
        }
        if !blocks.is_empty() {
            let way = self.load(t::U64, block.p, ops.last().unwrap().at);
            return self.asm_blocks(way, &blocks, has(NORETURN));
        }
        Self::unit()
    }
    /// The blocks of `label`, of which `way` is the number of one, from 1 on, or 0 if the text got to its end, which it
    /// does not if `never`.
    fn asm_blocks(&mut self, way: Ref, blocks: &[u32], never: bool) -> E {
        let (end, out) = (self.p, self.label());
        // They are no part of the `unsafe` block around.
        let (uns, div) = (std::mem::replace(&mut self.uns, false), std::mem::take(&mut self.div));
        let mut all = never;
        for (i, b) in blocks.iter().enumerate() {
            let next = self.label();
            let n = self.imm(i as i64 + 1);
            let c = self.bin(op::EQ, t::U64, way, n);
            self.br(false, c, next);
            if self.tl_on {
                self.tl.forks(trail::K::If, *b);
            }
            let (mark, s0) = (self.undo.len(), self.due());
            self.p = *b;
            let e = self.body(t::UNIT, ND);
            let ends = self.sh(e.ty()) == t::NEVER;
            if ends {
                if self.tl_on {
                    self.tl_ends(t::NEVER);
                }
            } else {
                self.coerce(e, t::UNIT);
            }
            all &= std::mem::take(&mut self.div) || ends;
            self.leave(s0);
            self.pop_scope(mark);
            if self.tl_on {
                self.room.tl.put(trail::K::Arm, 0, self.room.p, 0, 0);
            }
            if !self.dead {
                self.jmp(out);
            }
            self.bind(next);
        }
        if never {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
            self.dead = true;
            if self.tl_on {
                self.tl_ends(t::NEVER);
            }
        }
        if self.tl_on {
            for _ in blocks {
                self.room.tl.put(trail::K::Join, 0, self.room.p, 0, 0);
            }
        }
        self.bind(out);
        (self.p, self.uns, self.div) = (end, uns, div | all);
        if all {
            Self::never()
        } else {
            Self::unit()
        }
    }
    /// Makes objects of the sections in the text that are loaded, and returns the rest.
    #[cold]
    fn asm_sections(&self, tk: u32, text: &str) -> String {
        let g = self.g;
        let message = |m: String| {
            if m.starts_with("unsupported") {
                m
            } else {
                format!("in `asm!`: {m}")
            }
        };
        let (rest, loaded) = crate::asm::sections(text).unwrap_or_else(|m| fail(tk, message(m)));
        for section in loaded {
            let (name, bytes, align) = crate::asm::data(g.target, &section).unwrap_or_else(|m| fail(tk, message(m)));
            g.objs.has_room();
            let mut statics = g.asm_statics.lock().unwrap();
            statics.entry(name).or_insert_with(|| {
                g.new_obj(Obj {
                    unset: vec![],
                    bytes,
                    relocs: vec![],
                    align: align.max(g.pw),
                    cst: false,
                    own: None,
                    var: true,
                    val: false,
                })
            });
        }
        rest
    }
    /// The call that stands for the assembly: `code` is the text if there are operands that come `later`.
    fn asm_call(&mut self, tk: u32, lists: &[Vec<u32>; 3], later: &[Ref], align: u32, code: &[u8], block: Dst) {
        let g = self.g;
        let counts = lists.iter().map(|l| l.len() as u32);
        let mut bytes = vec![];
        for w in counts
            .chain([if later.is_empty() { 0 } else { tk }, align])
            .chain(lists.iter().flatten().copied())
        {
            bytes.extend(w.to_le_bytes());
        }
        bytes.extend(code);
        let obj = g.obj(Obj {
            unset: vec![],
            bytes,
            relocs: vec![],
            align: 4,
            cst: false,
            own: None,
            var: false,
            val: false,
        });
        let Some(f) = self.asm_fn() else {
            fail(tk, "unsupported: `asm!` with this core")
        };
        let base = self.args.len();
        let t0 = self.pos();
        self.args.extend([(block.p, t0), (mk(OBJ, obj), t0)]);
        self.args.extend(later.iter().map(|r| (*r, t0)));
        self.emit_call(f, t::UNIT, base, ND, SIMDC);
    }
    /// Which part of the slot of an operand of type `t` is loaded into its register: 0 all of it, else 1 plus the
    /// logarithm of its size. A processor that loads more than was just stored waits until the store has been done,
    /// which for an `asm!` of two instructions in a loop took most of the time. All of it too if `t` is not known yet.
    fn narrow(&self, t: Ty) -> u32 {
        let t = self.norm(t, false);
        if t.is_local() {
            return 0;
        }
        match self.g.layout(t).size {
            size @ (1 | 2 | 4 | 8) => size.trailing_zeros() + 1,
            _ => 0,
        }
    }
    /// Does the `asm!` at `tk` name a register of 512 bits, or their class?
    fn asm_whole(&self, tk: u32) -> bool {
        let g = self.g;
        let class = g.syms.find("zmm_reg").map(|s| tok(k::IDENT, s));
        let end = tk + 1 + g.tok(tk + 1).payload();
        (tk + 1..end).any(|p| {
            let t = g.tok(p);
            Some(t) == class || t.kind() == k::STR && g.lit(t.payload()).starts_with(b"\"zmm")
        })
    }
    /// The first of the fns that stand for the same `global_asm!` as this one.
    fn asm_first(&self) -> FnId {
        let fns = &self.g.fns;
        let body = fns[self.cur.unwrap()].body();
        let cur = self.cur.unwrap();
        FnId::at(0).run(cur.bits()).find(|f| fns[*f].body() == body).unwrap_or(cur)
    }
    /// The body of a fn that stands for a name in the `global_asm!` at `tk`, if that is known already and another fn
    /// has its code: a jump into that. A text can have hundreds of names and megabytes.
    #[cold]
    fn asm_entry(&mut self, tk: u32) -> Option<E> {
        let g = self.g;
        let entries = g.entries.lock().unwrap().get(&tk).cloned()?;
        if Some(entries.first) == self.cur {
            return None;
        }
        let at = *entries.at.get(g.export_name(self.cur.unwrap()))?;
        self.p = tk + 1;
        self.p += self.t().payload() + 1;
        self.b.lib |= crate::pre::NAKED;
        let ty = self.mkfndef(entries.first, g.intern_tuple(&[]));
        let first = self.reify(E::new(ty, Unit));
        let first = self.s(first);
        let block = self.memlocal(g.intern(Tk::Array(t::U128, Len::of(1))));
        self.asm_call(tk, &Default::default(), &[first], 1, crate::asm::far_entry(at).as_bytes(), block);
        self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
        (self.dead, self.div) = (true, true);
        Some(Self::never())
    }
    /// What the text jumps to for its blocks: there register `r` gets the number of the block.
    fn asm_ways(&self, mut text: String, r: u32, n: usize) -> String {
        let x86 = self.g.target.arch == Arch::X64;
        let r = crate::asm::regname(self.g.target, Class::Reg, r, Some(if x86 { 'e' } else { 'w' })).unwrap();
        let (jump, sign) = if x86 { ("jmp", "") } else { ("b", "#") };
        for i in 0..=n {
            if i != 0 {
                text += &format!("\n{}:", way(i - 1));
            }
            text += &format!("\nmov {r}, {sign}{i}\n{jump} {}", way(n));
        }
        text + &format!("\n{}:\nnop\n", way(n))
    }
    /// Is what starts at `q` a string, or a macro that gives one? The text of a `global_asm!`: `{0}:` where `.globl
    /// {0}` is and `sym` names a declaration becomes a label with that name. The code begins with what this fn stands
    /// for.
    #[cold]
    fn asm_labels(&self, mut text: String, ops: &mut [Op]) -> String {
        let g = self.g;
        let mac = if g.target.os == "macos" { "_" } else { "" };
        for n in crate::asm::globals(&text) {
            let Some(s) = n.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
                continue;
            };
            let i = if s.is_empty() {
                Some(0)
            } else {
                s.parse()
                    .ok()
                    .or_else(|| ops.iter().position(|o| o.name.is_some_and(|x| g.name(x) == s)))
            };
            let Some((o, r)) = i.and_then(|i: usize| ops.get_mut(i)).and_then(|o| {
                let r = o.later?.0;
                Some((o, r))
            }) else {
                continue;
            };
            let Some(f) = self
                .b
                .insts
                .get(ri(r))
                .filter(|k| rk(r) == TMP && k.op == op::FNADDR)
                .and_then(|k| match g.kind(Ty::of_bits(k.b)) {
                    Tk::FnDef(f, _) => Some(f),
                    _ => None,
                })
            else {
                continue;
            };
            let name = format!("{mac}{}", g.link_name(&g.fns[f]));
            o.used = true;
            text = text
                .lines()
                .map(|l| {
                    if l.trim_start().starts_with(".glob") {
                        l.replace(&n, &name)
                    } else {
                        l.replace(&format!("{n}:"), &format!("{name}:"))
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
        if !g.exports.lock().unwrap().iter().any(|x| x.0.as_fn() == self.cur) {
            return text;
        }
        // Of several names it is that of the first fn, which has the code for all: see `asm_entry`.
        let shared = ops.is_empty() && g.target.arch == Arch::X64;
        let named = if shared { self.asm_first() } else { self.cur.unwrap() };
        crate::asm::entered(g.target, &text, &format!("{mac}{}", g.export_name(named)))
    }
    /// The token behind the attributes at the cursor, which can only be `cfg`.
    #[cold]
    fn behind_attrs(&self) -> u32 {
        let mut q = self.p;
        while self.g.tok(q) == k::HASH {
            if self.g.tok(q + 1) == k::BANG {
                fail(q, "an inner attribute is not permitted in this context");
            }
            if !matches!(self.g.name(self.g.tok(q + 2).payload()), "cfg" | "cfg_attr") {
                fail(q, "this attribute is not supported on assembly");
            }
            q += 2 + self.g.tok(q + 1).payload();
        }
        q
    }
    /// Goes over attributes at the cursor. Does a `cfg` take away what is behind them? Then that too, up to the next
    /// argument.
    #[inline]
    fn asm_gone(&mut self, end: u32) -> bool {
        self.t() == k::HASH && self.asm_gone1(end)
    }
    #[cold]
    fn asm_gone1(&mut self, end: u32) -> bool {
        self.behind_attrs();
        let (q, r) = crate::collect::attrs(self.g, self.p);
        self.p = q;
        if r & crate::collect::OFF == 0 {
            return false;
        }
        self.p = self.comma(q, end);
        self.eat(k::COMMA);
        true
    }
    fn asm_string(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        matches!(self.g.tok(q).kind(), k::STR | k::MACID)
    }
    fn asm_fn(&self) -> Option<u32> {
        let g = self.g;
        let s = g.syms.find("asm_")?;
        let real = g
            .syms
            .find("intrinsics_")
            .map(|n| g.names.get(g.core.peek().0, n).ty)
            .filter(|m| dk(*m) == d::MOD)
            .map(|m| di(m) as u32);
        [real, Some(g.intrm.peek())]
            .into_iter()
            .flatten()
            .filter(|m| *m != NONE)
            .find_map(|m| {
                let f = g.names.get(m, s).val;
                (dk(f) == d::FN).then_some(di(f) as u32)
            })
    }
    fn asm_place(&self, e: E, q: u32) {
        if !matches!(e.v(), Var(_) | L(..))
            && !(matches!(e.v(), F(..)) && self.is_fat(e.ty()))
            && self.sh(e.ty()) != t::NEVER
        {
            fail(q, "invalid asm output");
        }
    }
    /// May `a` go in and `b` come out of one register?
    fn asm_like(&self, a: Ty, b: Ty) -> bool {
        let f = |t: Ty| {
            if mods(t) != 0 || matches!(self.g.itself(t), Some(Tk::FnPtr(_, _))) || t == t::USIZE || t == t::ISIZE {
                t::USIZE
            } else {
                t
            }
        };
        Ty::any_local([a, b]) || a == b || f(a) == f(b) || {
            let n = |t: Ty| self.g.layout(t);
            f(a) == t::USIZE && f(b) == t::USIZE || is_int(a) && is_int(b) && n(a).size == n(b).size
        }
    }
    /// The type of an operand, if it may be one. It may be known only at the end of the body.
    fn asm_type(&mut self, t: Ty, c: Class, q: u32, input: bool) -> Ty {
        let ty = self.norm(t, false);
        if ty.is_local() {
            self.asms.push((ty, c, q, input));
            return ty;
        }
        self.asm_known(ty, c, q, input);
        ty
    }
    #[cold]
    pub(super) fn asm_settle(&mut self) {
        for (t, c, q, input) in std::mem::take(&mut self.asms) {
            let ty = self.norm(t, true);
            if ty.is_local() {
                fail(q, "type annotations needed");
            }
            self.asm_known(ty, c, q, input);
        }
    }
    fn asm_known(&self, ty: Ty, c: Class, q: u32, input: bool) {
        let g = self.g;
        if ty == t::NEVER {
            return;
        }
        let mut x = ty;
        if let Tk::App(a, l) = g.kind(x) {
            if mods(x) == 0 && g.is_lang(a, La::MAYBE_UNINIT) {
                x = g.list(l)[0];
            }
        }
        let v = g.vector(x);
        let ok = if mods(x) != 0 {
            !g.is_fat(x) && (input || matches!(g.deref(x).0, CPTR | MPTR))
        } else {
            is_int(x) || matches!(x, t::F32 | t::F64) || v.is_some() || matches!(g.itself(x), Some(Tk::FnPtr(_, _)))
        };
        if !ok {
            fail(q, format!("cannot use value of type `{}` for inline assembly", g.tyname(ty)));
        }
        let z = g.layout(x).size;
        let x86 = g.target.arch == Arch::X64;
        let fits = match c {
            Class::Reg | Class::Abcd => v.is_none() && z <= g.pw && !(x86 && z == 1),
            Class::Byte => v.is_none() && z == 1,
            Class::Mask => is_int(x) && z <= 8,
            Class::Vreg | Class::Low | Class::Ymm | Class::Zmm => {
                let most = match c {
                    Class::Zmm => 64,
                    Class::Ymm => 32,
                    _ => 16,
                };
                z <= most
                    && if v.is_some() {
                        z > if x86 { 15 } else { 7 }
                    } else {
                        (if x86 { 4 } else { 1 }..16).contains(&z)
                    }
            }
            Class::Const | Class::Label => false,
            Class::Clobber => fail(q, "this register can only be used as a clobber"),
        };
        if !fits {
            fail(q, format!("type `{}` cannot be used with this register class", g.tyname(ty)));
        }
    }
    /// Those named come first, then the others get what is left.
    fn asm_registers(&self, ops: &mut [Op]) {
        let t = self.g.target;
        for i in 0..ops.len() {
            for j in 0..i {
                let (a, b) = (&ops[j], &ops[i]);
                let clobbers = a.class == Class::Clobber || b.class == Class::Clobber;
                if clobbers || a.reg.is_none() || a.reg != b.reg || !a.class.shares(b.class) {
                    continue;
                }
                // One that goes in and one that comes out late may share it.
                if a.ins && !a.out && b.late && !b.ins || b.ins && !b.out && a.late && !a.ins {
                    continue;
                }
                let n = crate::asm::regname(t, a.class, a.reg.unwrap(), None).unwrap();
                fail(b.tk, format!("register `{n}` conflicts with register `{n}`"));
            }
        }
        for i in 0..ops.len() {
            if ops[i].reg.is_some() || matches!(ops[i].class, Class::Const | Class::Label) {
                continue;
            }
            let c = ops[i].class;
            let free = |strict: bool| {
                crate::asm::pool(t, c).iter().copied().find(|r| {
                    !ops.iter().any(|o| {
                        o.reg == Some(*r)
                            && o.class != Class::Clobber
                            && o.class.shares(c)
                            && (strict
                                || !(o.ins && !o.out && ops[i].late && !ops[i].ins
                                    || ops[i].ins && !ops[i].out && o.late && !o.ins))
                    })
                })
            };
            let Some(r) = free(true).or_else(|| free(false)) else {
                fail(ops[i].tk, "inline assembly requires more registers than available")
            };
            ops[i].reg = Some(r);
        }
    }
    /// Puts the operands into the text.
    fn asm_text(&self, tk: u32, text: &str, ops: &mut [Op], att: bool) -> String {
        let bad = |m: &str| -> ! { fail(tk, format!("invalid asm template string: {m}")) };
        let (mut out, mut next) = (String::new(), 0);
        let mut l = text.chars().peekable();
        // Those with a register of their own do not count.
        let free: Vec<usize> = (0..ops.len()).filter(|i| !ops[*i].named).collect();
        let mut later = 0;
        while let Some(c) = l.next() {
            if c == '}' {
                if l.next() != Some('}') {
                    bad("unmatched `}` found");
                }
                out.push('}');
                continue;
            }
            if c != '{' {
                out.push(c);
                continue;
            }
            if l.peek() == Some(&'{') {
                l.next();
                out.push('{');
                continue;
            }
            let mut s = String::new();
            loop {
                match l.next() {
                    Some('}') => break,
                    Some(c) => s.push(c),
                    None => bad("expected `}` but string was terminated"),
                }
            }
            let (n, m) = s
                .split_once(':')
                .map_or((s.trim(), None), |(n, m)| (n.trim(), Some(m.trim()).filter(|m| !m.is_empty())));
            let i = if n.is_empty() {
                next += 1;
                free.get(next - 1)
                    .copied()
                    .unwrap_or_else(|| bad(&format!("invalid reference to argument at index {}", next - 1)))
            } else if let Ok(i) = n.parse::<usize>() {
                if i >= ops.len() {
                    bad(&format!("invalid reference to argument at index {i}"));
                }
                if !free.contains(&i) {
                    bad("explicit register arguments cannot be used in the asm template");
                }
                i
            } else {
                ops.iter()
                    .position(|o| o.name.is_some_and(|x| self.g.name(x) == n))
                    .unwrap_or_else(|| bad(&format!("there is no argument named `{n}`")))
            };
            if let Some((_, n)) = &mut ops[i].later {
                if !ops[i].used {
                    *n = later;
                    later += 1;
                }
            }
            ops[i].used = true;
            if let Some((_, n)) = ops[i].later {
                if m.is_some() {
                    bad("asm template modifiers are not allowed for `const` and `sym` arguments");
                }
                out += &crate::asm::mark(n);
                continue;
            }
            if let Some(v) = ops[i].val {
                if m.is_some() {
                    bad(if ops[i].class == Class::Label {
                        "asm template modifiers are not allowed for `label` arguments"
                    } else {
                        "asm template modifiers are not allowed for `const` arguments"
                    });
                }
                if ops[i].class == Class::Label {
                    out += &way(v as usize);
                    continue;
                }
                out += &v.to_string();
                continue;
            }
            if m.is_some_and(|m| m.chars().count() != 1) {
                bad("asm template modifier must be a single character");
            }
            match crate::asm::regname(
                self.g.target,
                ops[i].class,
                ops[i].reg.unwrap(),
                m.and_then(|m| m.chars().next()),
            ) {
                Ok(s) => {
                    if att {
                        out.push('%');
                    }
                    out += &s;
                }
                Err(m) => bad(&m),
            }
        }
        out
    }
}

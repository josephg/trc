//! The work itself: what a signature, a body, an instance comes to. Plain functions that reach everything outside of
//! them through `Ask`, so that whoever implements it can write down what was read. Engine and yardstick share them.
//! Resolving is real; there is no inference, and code is pretended.
use super::{model::*, syntax::*, types::*};
use derust_facts::{holds, holds_nothing, FactId, Held, Stopped};

type R<T> = Result<T, Stopped>;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Say {
    NoName,
    Ambiguous,
    NoType,
    NoImport,
    NoMacro,
    AmbiguousMacro,
    NoRule,
    Overflow,
    TooDeep,
    NoEnv,
    NoFile,
    NoNominal,
    Cycle,
}
/// `tok`: counted from the start of the head, or of the body if `in_body`.
#[derive(Clone, PartialEq, Debug)]
pub struct Msg {
    pub in_body: bool,
    pub tok: u32,
    pub say: Say,
    pub name: Sym,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sig {
    pub params: Box<[Sym]>,
    pub inputs: Box<[Ty]>,
    pub output: Option<Ty>,
    pub bounds: Box<[Def]>,
    /// aliases it was expanded from
    pub rings: Box<[ItemId]>,
}
holds! { impl Holds<Held<Ty>> for struct Sig { params, inputs, output, bounds, rings } }
#[derive(Clone, PartialEq, Debug)]
pub enum Entry {
    Def(Def),
    Assoc(Ty, Sym, Box<[ItemId]>),
    Method(Sym, Box<[ItemId]>),
    Macro(Def),
    Const(ItemId, ConstVal),
    Fields(ItemId, u64),
    Text(u64),
}
holds! { impl Holds<Held<Ty>> for enum Entry {
    Def(def), Assoc(of, name, impls), Method(name, impls), Macro(def), Const(item, value), Fields(item, hash),
        Text(hash),
} }
#[derive(Clone, PartialEq, Debug)]
pub enum Call {
    Item(ItemId, Box<[Ty]>),
    /// by the implementation for the type, once it is known
    Trait(Ty, Sym, Box<[ItemId]>),
}
holds! { impl Holds<Held<Ty>> for enum Call { Item(item, args), Trait(of, name, impls) } }
#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Sig(Sig),
    Header(
        Sig,
        Option<Def>,
        /// `impl T for <A as B>::C`: where it stands is not in the header
        Option<Open>,
    ),
    /// where such a one stands
    Stands(Option<Ty>),
    Fields(Box<[(Sym, Ty)]>, u64),
    Const(ConstVal, Box<[ItemId]>),
    Use(Box<[[Box<[Def]>; 3]]>),
    Body {
        entries: Box<[Entry]>,
        calls: Box<[Call]>,
        text: u64,
        exists: bool,
    },
    Inst {
        code: u64,
        callees: Box<[FactId]>,
    },
    // small answers that keep changes from spreading
    Name(Box<[Cand]>),
    Traits(Box<[ItemId]>),
    Methods(Box<[ItemId]>),
    Textual(Box<[ItemId]>, bool),
}
holds! { impl Holds<Held<Ty>> for enum Val {
    Sig(sig), Header(sig, of, open), Stands(at), Fields(fields, hash), Const(value, rings), Use(found),
    Body { entries, calls, text, exists }, Inst { code, callees },
    Name(found), Traits(all), Methods(all), Textual(macros, stops),
} }
pub struct Out {
    pub val: Val,
    pub msgs: Box<[Msg]>,
}
holds! { impl Holds<Held<Ty>> for struct Out { val, msgs } }
holds_nothing!(Msg);
/// What an open header asks for: the type `name` that the implementation of the trait `asks` for `me` gives.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Open {
    pub asks: ItemId,
    pub me: Ty,
    pub name: Sym,
}
holds! { impl Holds<Held<Ty>> for struct Open { asks, me, name } }

/// What a unit may know of the world. Kind, name and scope of an item never change, so they are free.
pub trait Ask<'b> {
    fn view(&self) -> View<'b>;
    fn syms(&self) -> &'b Symbols;
    fn types(&self) -> &'b Types;
    fn note(&mut self, a: Ask32);
    fn cell(&mut self, k: Key) -> Vec<Cand>;
    fn leaf(&mut self, l: LeafId, ns: Ns) -> Vec<Def>;
    fn globs(&mut self, m: ItemId) -> Vec<ItemId>;
    fn textual(&mut self, at: ItemId, sub: Option<u32>, n: Sym) -> R<(&'b [ItemId], bool)>;
    /// `None`: it is being made by those who wait for us. A ring.
    fn sig(&mut self, i: ItemId) -> R<Option<&'b Sig>>;
    fn header(&mut self, i: ItemId) -> R<Option<&'b Sig>>;
    fn constant(&mut self, i: ItemId) -> R<Option<ConstVal>>;
    fn fields(&mut self, i: ItemId) -> R<u64>;
    fn body(&mut self, i: ItemId) -> R<&'b Val>;
    fn traits(&mut self, scope: ItemId) -> R<&'b [ItemId]>;
    fn methods(&mut self, scope: ItemId, n: Sym) -> R<&'b [ItemId]>;
    fn impls(&mut self, t: Def, h: Head32) -> &'b [ItemId];
    /// Does an open implementation of this trait need, in the end, all implementations of the same trait?
    fn in_ring(&mut self, t: Def) -> bool;
    fn inherent(&mut self, d: Def, n: Sym) -> Vec<ItemId>;
    fn ty(&mut self, k: TyKind) -> Ty;
    fn inst(&mut self, i: ItemId, args: Box<[Ty]>) -> FactId;
    /// Where it stands, line by line.
    fn place(&mut self, i: ItemId);
    fn env(&mut self, n: &str) -> bool;
    /// A hash of what stands in the file.
    fn file(&mut self, n: &str) -> Option<u64>;
    fn member(&mut self, scope: ItemId, ns: Ns, n: Sym) -> Vec<ItemId> {
        self.note(q::cell((scope, ns, n)));
        self.view().raw((scope, ns, n)).iter().map(|l| l.0).collect()
    }
    fn extern_(&mut self, krate: usize, n: Sym) -> Option<Def> {
        self.note(q::extern_(krate, n));
        super::solve::extern_crate(self.view(), self.syms(), krate, n)
    }
}

const PRIMS: &[&str] = &[
    "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize", "f32", "f64", "bool",
    "char", "str",
];
const PRELUDE_T: &[&str] = &[
    "Option",
    "Result",
    "Vec",
    "String",
    "Box",
    "Send",
    "Sync",
    "Sized",
    "Copy",
    "Clone",
    "Drop",
    "Fn",
    "FnMut",
    "FnOnce",
    "AsyncFn",
    "AsyncFnMut",
    "AsyncFnOnce",
    "Iterator",
    "IntoIterator",
    "DoubleEndedIterator",
    "ExactSizeIterator",
    "Extend",
    "FromIterator",
    "Default",
    "PartialEq",
    "Eq",
    "PartialOrd",
    "Ord",
    "AsRef",
    "AsMut",
    "Into",
    "From",
    "TryFrom",
    "TryInto",
    "ToString",
    "ToOwned",
    "Unpin",
    "Future",
    "IntoFuture",
];
const PRELUDE_V: &[&str] = &[
    "Some",
    "None",
    "Ok",
    "Err",
    "Box",
    "Vec",
    "String",
    "drop",
    "size_of",
    "size_of_val",
    "align_of",
    "align_of_val",
];
const STD_MACROS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "cfg",
    "column",
    "compile_error",
    "concat",
    "dbg",
    "env",
    "eprint",
    "eprintln",
    "file",
    "format",
    "format_args",
    "include",
    "include_bytes",
    "include_str",
    "line",
    "matches",
    "module_path",
    "option_env",
    "panic",
    "print",
    "println",
    "stringify",
    "thread_local",
    "todo",
    "try",
    "unimplemented",
    "unreachable",
    "vec",
    "write",
    "writeln",
    "addr_of",
    "is_x86_feature_detected",
    "const_format_args",
    "global_asm",
    "asm",
    "concat_idents",
    "assert_matches",
    "pin",
];
pub fn std_macro(t: &str) -> bool {
    STD_MACROS.contains(&t)
}
fn prelude(ns: Ns, s: &str) -> bool {
    match ns {
        Ns::T => PRELUDE_T.contains(&s),
        Ns::V => PRELUDE_V.contains(&s),
        _ => false,
    }
}
/// How deep types may nest in an instance. A property of the instance, so no path to it matters.
pub const DEEPEST_TYPE: u32 = 5;
const DEEPEST_MACRO: u32 = 32;
/// How many macros one body may expand. With pretended matching a real macro may never come to its end.
pub const MOST_MACROS: u32 = 1000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Res {
    Def(Def),
    Ty(Ty),
    /// a name within a type
    Assoc(Ty, Sym),
    None(usize),
    Ambiguous(usize),
}
struct Cx {
    owner: ItemId,
    scope: ItemId,
    params: Vec<Sym>,
    me: Option<Ty>,
    msgs: Vec<Msg>,
    in_body: bool,
    rings: Vec<ItemId>,
    bad: bool,
}

impl Cx {
    /// The parameters in force: those of the impl or trait around, then its own.
    fn new<'b>(a: &mut impl Ask<'b>, owner: ItemId, own: &[Sym]) -> R<Cx> {
        let v = a.view();
        let scope = v.item(owner).scope;
        let mut c = Cx {
            owner,
            scope: v.lexical(scope),
            params: vec![],
            me: None,
            msgs: vec![],
            in_body: false,
            rings: vec![],
            bad: false,
        };
        match v.item(scope).kind {
            Kind::Impl => {
                if let Some(h) = a.header(scope)? {
                    c.params.extend_from_slice(&h.params);
                    c.me = h.output
                }
            }
            Kind::Trait => {
                if let Some(s) = a.sig(scope)? {
                    c.params.extend_from_slice(&s.params)
                }
                c.me = Some(a.ty(TyKind::Param(0)))
            }
            _ => {}
        }
        c.params.extend_from_slice(own);
        Ok(c)
    }
    fn say(&mut self, tok: u32, say: Say, name: Sym) {
        self.msgs.push(Msg { in_body: self.in_body, tok, say, name })
    }
}
fn args<'b>(a: &mut impl Ask<'b>, c: &mut Cx, t: &[Token], v: &[TyAst], at: Option<u32>) -> R<Box<[Ty]>> {
    v.iter().map(|x| ty(a, c, t, x, at)).collect()
}

/// `t`: the slice in which the path stands. `at`: where to report it, if not at its own token.
fn path<'b>(a: &mut impl Ask<'b>, c: &mut Cx, t: &[Token], p: &PathAst, ns: Ns, at: Option<u32>) -> R<Res> {
    let v = a.view();
    let krate = c.owner.krate();
    let home = v.module(c.scope);
    let n = p.segs.len();
    let mut i = 0;
    let mut cur;
    if let Some((of, k)) = &p.of {
        let of = ty(a, c, t, of, at)?;
        let Some(s) = p.segs.get(*k) else {
            return Ok(Res::None(0));
        };
        return Ok(Res::Assoc(of, s.name));
    }
    match p.start {
        Start::Crate(k) => {
            cur = match super::solve::crate_named(v, k) {
                Some(r) => Def::item(r),
                None => return Ok(Res::None(0)),
            }
        }
        Start::Global => {
            let Some(s) = p.segs.first() else {
                return Ok(Res::None(0));
            };
            i = 1;
            cur = match a.extern_(krate, s.name) {
                Some(d) => d,
                None => return Ok(Res::None(0)),
            }
        }
        Start::Plain => {
            let mut m = home;
            while let Some(s) = p.segs.get(i) {
                if s.name == kw::CRATE {
                    m = v.krate(krate).root
                } else if s.name == kw::SUPER {
                    let Some(q) = v.parent_module(m) else {
                        return Ok(Res::None(i));
                    };
                    m = q
                } else if s.name != kw::SELF {
                    break;
                }
                i += 1;
            }
            cur = Def::item(m);
            if i == 0 {
                let Some(first) = p.segs.first() else {
                    return Ok(Res::None(0));
                };
                let f = first.name;
                i = 1;
                let ns1 = if n == 1 { ns } else { Ns::T };
                if f == kw::SELF_TY {
                    let Some(me) = c.me else { return Ok(Res::None(0)) };
                    return Ok(if n == 1 {
                        Res::Ty(me)
                    } else {
                        within(a, me, p.segs[1].name)?
                    });
                }
                if let Some(k) = c.params.iter().rposition(|x| *x == f) {
                    let t = a.ty(TyKind::Param(k as u32));
                    return Ok(if n == 1 {
                        Res::Ty(t)
                    } else {
                        Res::Assoc(t, p.segs[1].name)
                    });
                }
                let mut s = Some(c.scope);
                let mut found = Pick::None;
                while let Some(x) = s {
                    found = pick(&a.cell((x, ns1, f)), |_| true);
                    if found != Pick::None {
                        break;
                    }
                    s = v.outer(x)
                }
                cur = match found {
                    Pick::One(d) => d,
                    Pick::Many => return Ok(Res::Ambiguous(0)),
                    Pick::None => {
                        let text = a.syms().text(f);
                        if ns1 == Ns::T
                            && let Some(d) = a.extern_(krate, f)
                        {
                            d
                        } else if ns1 == Ns::T && PRIMS.contains(&text) {
                            let t = a.ty(TyKind::Prim(f));
                            return Ok(if n == 1 {
                                Res::Ty(t)
                            } else {
                                Res::Assoc(t, p.segs[1].name)
                            });
                        } else if prelude(ns1, text) {
                            Def::ext_root(kw::STD, a.syms()).join(f, a.syms()).unwrap()
                        } else {
                            return Ok(Res::None(0));
                        }
                    }
                };
            }
        }
    }
    while i < n {
        let name = p.segs[i].name;
        let Some(m) = cur.as_item() else {
            match cur.join(name, a.syms()) {
                Some(d) => cur = d,
                None => return Ok(Res::None(i)),
            }
            i += 1;
            continue;
        };
        let last = i + 1 == n;
        match v.item(m).kind {
            Kind::Mod => {
                cur = match pick(&a.cell((m, if last { ns } else { Ns::T }, name)), |vis| v.sees(home, vis)) {
                    Pick::One(d) => d,
                    Pick::None => return Ok(Res::None(i)),
                    Pick::Many => return Ok(Res::Ambiguous(i)),
                }
            }
            Kind::Enum if let Some(x) = a.member(m, if last { ns } else { Ns::T }, name).first() => cur = Def::item(*x),
            Kind::Struct | Kind::Enum | Kind::Union => {
                let g = args(a, c, t, &p.segs[i - 1].args, at)?;
                let t = a.ty(TyKind::Adt(cur, g));
                return Ok(Res::Assoc(t, name));
            }
            Kind::Trait => {
                return Ok(match a.member(m, if last { ns } else { Ns::T }, name).first() {
                    Some(x) => Res::Def(Def::item(*x)),
                    None => {
                        let t = a.ty(TyKind::Infer);
                        Res::Assoc(t, name)
                    }
                })
            }
            Kind::Type => {
                let g = args(a, c, t, &p.segs[i - 1].args, at)?;
                let t = alias(a, c, m, &g)?;
                return within(a, t, name);
            }
            _ => return Ok(Res::None(i)),
        }
        i += 1;
    }
    Ok(Res::Def(cur))
}
/// A name within a type: a variant, or what an implementation gives.
fn within<'b>(a: &mut impl Ask<'b>, t: Ty, name: Sym) -> R<Res> {
    if let TyKind::Adt(d, _) = a.types().kind(t)
        && let Some(e) = d.as_item()
        && a.view().item(e).kind == Kind::Enum
        && let Some(x) = a.member(e, Ns::V, name).first()
    {
        return Ok(Res::Def(Def::item(*x)));
    }
    Ok(Res::Assoc(t, name))
}
fn alias<'b>(a: &mut impl Ask<'b>, c: &mut Cx, i: ItemId, args: &[Ty]) -> R<Ty> {
    // an associated type has no target of its own to look at
    if matches!(a.view().item(a.view().item(i).scope).kind, Kind::Trait | Kind::Impl) {
        return Ok(a.ty(TyKind::Opaque));
    }
    c.rings.push(i);
    let target = a.sig(i)?.and_then(|s| s.output);
    let Some(t) = target else {
        c.bad = true;
        return Ok(a.ty(TyKind::Bad));
    };
    if *a.types().kind(t) == TyKind::Bad {
        c.bad = true
    }
    Ok(subst(a, t, args))
}
pub fn subst<'b>(a: &mut impl Ask<'b>, t: Ty, args: &[Ty]) -> Ty {
    let k = a.types().kind(t);
    match k {
        TyKind::Param(i) => args.get(*i as usize).copied().unwrap_or_else(|| a.ty(TyKind::Infer)),
        k if k.parts().is_empty() => t,
        k => {
            let k = k.map(|t| subst(a, t, args));
            a.ty(k)
        }
    }
}
fn ty<'b>(a: &mut impl Ask<'b>, c: &mut Cx, t: &[Token], x: &TyAst, at: Option<u32>) -> R<Ty> {
    let k = match x {
        TyAst::Path(p) => {
            let last = p.segs.last();
            let r = path(a, c, t, p, Ns::T, at)?;
            match r {
                Res::Ty(t) => return Ok(t),
                Res::Assoc(t, n) => TyKind::Proj(t, n),
                Res::Def(d) => {
                    let g = args(a, c, t, last.map_or(&[], |s| &s.args), at)?;
                    match d.as_item().map(|i| (i, a.view().item(i).kind)) {
                        None | Some((_, Kind::Struct | Kind::Enum | Kind::Union)) => TyKind::Adt(d, g),
                        Some((i, Kind::Type)) => return alias(a, c, i, &g),
                        Some((_, Kind::Trait)) => TyKind::Dyn([d].into()),
                        _ => {
                            c.say(at.unwrap_or(p.tok), Say::NoType, last.map_or(kw::NONE, |s| s.name));
                            TyKind::Bad
                        }
                    }
                }
                Res::None(i) => {
                    // a constant as an argument looks like a type
                    if p.segs.len() == 1
                        && p.start == Start::Plain
                        && matches!(path(a, c, t, p, Ns::V, at)?, Res::Def(_))
                    {
                        TyKind::Opaque
                    } else {
                        c.say(at.unwrap_or(p.tok), Say::NoName, p.segs.get(i).map_or(kw::NONE, |s| s.name));
                        TyKind::Bad
                    }
                }
                Res::Ambiguous(i) => {
                    c.say(at.unwrap_or(p.tok), Say::Ambiguous, p.segs[i].name);
                    TyKind::Bad
                }
            }
        }
        TyAst::Ref(m, x) => TyKind::Ref(*m, ty(a, c, t, x, at)?),
        TyAst::Ptr(m, x) => TyKind::Ptr(*m, ty(a, c, t, x, at)?),
        TyAst::Tuple(v) => TyKind::Tuple(args(a, c, t, v, at)?),
        TyAst::Fn(v) => TyKind::Fn(args(a, c, t, v, at)?),
        TyAst::Slice(x) => TyKind::Slice(ty(a, c, t, x, at)?),
        TyAst::Array(x, r) => {
            let e = ty(a, c, t, x, at)?;
            let s = &t[r.0 as usize..r.1 as usize];
            let n = eval(a, c, s, &const_expr(s))?;
            if n == ConstVal::Bad {
                TyKind::Bad
            } else {
                TyKind::Array(e, n)
            }
        }
        TyAst::Dyn(v) => TyKind::Dyn(bounds(a, c, t, v, at)?),
        TyAst::Impl(v) => TyKind::Impl(bounds(a, c, t, v, at)?),
        TyAst::Lit(s) => TyKind::Lit(*s),
        TyAst::Never => TyKind::Never,
        TyAst::Infer => TyKind::Infer,
        TyAst::Opaque => TyKind::Opaque,
    };
    Ok(a.ty(k))
}
fn bounds<'b>(a: &mut impl Ask<'b>, c: &mut Cx, t: &[Token], v: &[PathAst], at: Option<u32>) -> R<Box<[Def]>> {
    let mut out = vec![];
    for p in v {
        for s in &p.segs {
            args(a, c, t, &s.args, at)?;
        }
        match path(a, c, t, p, Ns::T, at)? {
            Res::Def(d) => out.push(d),
            Res::None(i) => c.say(at.unwrap_or(p.tok), Say::NoName, p.segs.get(i).map_or(kw::NONE, |s| s.name)),
            Res::Ambiguous(i) => c.say(at.unwrap_or(p.tok), Say::Ambiguous, p.segs[i].name),
            _ => {}
        }
    }
    out.sort();
    out.dedup();
    Ok(out.into())
}
/// Whole numbers and named constants. All operands are looked at, so a ring gives the same wherever one enters it.
/// Constants of types are opaque: finding one needs the implementations, and those need this.
fn eval<'b>(a: &mut impl Ask<'b>, c: &mut Cx, t: &[Token], e: &Expr) -> R<ConstVal> {
    use ConstVal::*;
    Ok(match e {
        Expr::Opaque => Opaque,
        Expr::Num(at) => number(a.syms().text(Sym(t[*at as usize].val))).map_or(Opaque, Int),
        Expr::Neg(x) => match eval(a, c, t, x)? {
            Int(i) => Int(i.wrapping_neg()),
            v => v,
        },
        Expr::Bin(op, l, r) => {
            let (l, r) = (eval(a, c, t, l)?, eval(a, c, t, r)?);
            match (l, r) {
                (Bad, _) | (_, Bad) => Bad,
                (Int(l), Int(r)) => {
                    let v = match op {
                        b'+' => l.checked_add(r),
                        b'-' => l.checked_sub(r),
                        b'*' => l.checked_mul(r),
                        b'/' => l.checked_div(r),
                        b'%' => l.checked_rem(r),
                        b'&' => Some(l & r),
                        b'|' => Some(l | r),
                        b'<' => u32::try_from(r).ok().filter(|r| *r < 128).and_then(|r| l.checked_shl(r)),
                        _ => u32::try_from(r).ok().filter(|r| *r < 128).and_then(|r| l.checked_shr(r)),
                    };
                    v.map_or_else(
                        || {
                            c.say(0, Say::Overflow, kw::NONE);
                            Bad
                        },
                        Int,
                    )
                }
                _ => Opaque,
            }
        }
        Expr::Path(p) => {
            // messages about types within the path belong to the body
            let n = c.msgs.len();
            let r = path(a, c, t, p, Ns::V, None)?;
            c.msgs.truncate(n);
            if c.bad {
                return Ok(Bad);
            }
            match r {
                Res::None(_) | Res::Ambiguous(_) => Bad,
                Res::Def(d)
                    if let Some(i) = d.as_item()
                        && a.view().item(i).kind == Kind::Const
                        && !matches!(a.view().item(a.view().item(i).scope).kind, Kind::Trait | Kind::Impl) =>
                {
                    c.rings.push(i);
                    a.constant(i)?.unwrap_or(Bad)
                }
                _ => Opaque,
            }
        }
    })
}

/// A header whose outermost type is `<A as B>::C`, for a trait B of the project. Of all others the header says enough:
/// what stands further within is not looked up.
fn open<'b>(a: &mut impl Ask<'b>, c: &mut Cx, t: &[Token], x: &TyAst, output: Option<Ty>) -> R<Option<Open>> {
    let TyAst::Path(p) = x else { return Ok(None) };
    let Some((_, n)) = p.of else { return Ok(None) };
    if n == 0 || p.segs.len() != n + 1 {
        return Ok(None);
    }
    let of = PathAst { tok: p.tok, start: p.start, segs: p.segs[..n].to_vec(), of: None };
    // whatever is wrong with it was said when the type was read
    let said = c.msgs.len();
    let found = path(a, c, t, &of, Ns::T, None)?;
    c.msgs.truncate(said);
    let Res::Def(d) = found else { return Ok(None) };
    let (Some(asks), Some(TyKind::Proj(me, name))) = (d.as_item(), output.map(|o| a.types().kind(o))) else {
        return Ok(None);
    };
    Ok((a.view().item(asks).kind == Kind::Trait).then_some(Open { asks, me: *me, name: *name }))
}
/// Where an open implementation stands. All implementations of the trait that it asks are in their boxes.
pub fn stands<'b>(a: &mut impl Ask<'b>, of: Option<Def>, open: Open) -> R<Out> {
    let wrong = |say| {
        Ok(Out {
            val: Val::Stands(None),
            msgs: [Msg { in_body: false, tok: 0, say, name: open.name }].into(),
        })
    };
    let Some(of) = of else { return wrong(Say::NoNominal) };
    if a.in_ring(of) {
        return wrong(Say::Cycle);
    }
    let asks = Def::item(open.asks);
    let mut boxes = vec![a.impls(asks, BLANKET)];
    if let Some(head) = a.types().kind(open.me).head() {
        boxes.push(a.impls(asks, head))
    }
    let mut found = vec![];
    for i in boxes.into_iter().flatten() {
        for m in a.member(*i, Ns::T, open.name) {
            if a.view().item(m).kind == Kind::Type
                && let Some(t) = a.sig(m)?.and_then(|s| s.output)
            {
                found.push(subst(a, t, &[]))
            }
        }
    }
    found.sort();
    found.dedup();
    match found[..] {
        [t] => Ok(Out { val: Val::Stands(Some(t)), msgs: Box::default() }),
        [] => wrong(Say::NoName),
        _ => wrong(Say::Ambiguous),
    }
}

pub fn sig<'b>(a: &mut impl Ask<'b>, i: ItemId) -> R<Out> {
    let v = a.view();
    let kind = v.item(i).kind;
    let t = v.head(i);
    let h = head(kind, t);
    // `Self` is a trait's first parameter
    let own: Vec<Sym> = (kind == Kind::Trait)
        .then_some(kw::SELF_TY)
        .into_iter()
        .chain(h.params.iter().copied())
        .collect();
    let mut c = if kind == Kind::Impl {
        let s = v.item(i).scope;
        Cx {
            owner: i,
            scope: v.lexical(s),
            params: own,
            me: None,
            msgs: vec![],
            in_body: false,
            rings: vec![],
            bad: false,
        }
    } else {
        Cx::new(a, i, &own)?
    };
    if kind == Kind::Trait {
        c.me = Some(a.ty(TyKind::Param(0)))
    }
    let me: Option<Ty> = if matches!(kind, Kind::Struct | Kind::Enum | Kind::Union) {
        let g: Box<[Ty]> = (0..c.params.len()).map(|k| a.ty(TyKind::Param(k as u32))).collect();
        Some(a.ty(TyKind::Adt(Def::item(i), g)))
    } else {
        None
    };
    if me.is_some() {
        c.me = me
    }
    let inputs = args(a, &mut c, t, &h.inputs, None)?;
    let mut output = match &h.output {
        Some(x) => Some(ty(a, &mut c, t, x, None)?),
        None => me,
    };
    if kind == Kind::Impl {
        c.me = output
    }
    let mut tr = None;
    if let Some(p) = &h.of_trait {
        for s in &p.segs {
            args(a, &mut c, t, &s.args, None)?;
        }
        match path(a, &mut c, t, p, Ns::T, None)? {
            Res::Def(d) => tr = Some(d),
            Res::Ambiguous(i) => c.say(p.tok, Say::Ambiguous, p.segs[i].name),
            Res::None(i) => c.say(p.tok, Say::NoName, p.segs.get(i).map_or(kw::NONE, |s| s.name)),
            _ => {}
        }
    }
    if kind == Kind::Type && c.bad {
        output = Some(a.ty(TyKind::Bad))
    }
    let bounds = bounds(a, &mut c, t, &h.bounds, None)?;
    let of = h.of_trait.is_some();
    let open = match (kind, &h.output) {
        (Kind::Impl, Some(x)) if !of || tr.is_some() => open(a, &mut c, t, x, output)?,
        _ => None,
    };
    // who only passes through an alias need not know which
    let rings = if kind == Kind::Type {
        c.rings.sort();
        c.rings.dedup();
        c.rings.into()
    } else {
        Box::default()
    };
    let s = Sig { params: c.params.into(), inputs, output, bounds, rings };
    // an implementation of a trait that is not found is none
    Ok(Out {
        val: if kind == Kind::Impl {
            Val::Header(
                if of && tr.is_none() {
                    Sig { output: None, ..s }
                } else {
                    s
                },
                tr,
                open,
            )
        } else {
            Val::Sig(s)
        },
        msgs: c.msgs.into(),
    })
}
fn params_of<'b>(a: &mut impl Ask<'b>, i: ItemId) -> R<(Vec<Sym>, Option<Ty>)> {
    let k = a.view().item(i).kind;
    Ok(match a.sig(i)? {
        Some(s) => (s.params.to_vec(), if k == Kind::Fn { None } else { s.output }),
        None => (vec![], None),
    })
}
fn whole_cx<'b>(a: &mut impl Ask<'b>, i: ItemId) -> R<Cx> {
    let mut c = Cx::new(a, i, &[])?;
    let (p, me) = params_of(a, i)?;
    c.params = p;
    if matches!(a.view().item(i).kind, Kind::Struct | Kind::Enum | Kind::Union) {
        c.me = me
    }
    c.in_body = true;
    Ok(c)
}
pub fn fields<'b>(a: &mut impl Ask<'b>, i: ItemId) -> R<Out> {
    let v = a.view();
    let mut c = whole_cx(a, i)?;
    let t = v.body(i);
    a.note(q::cfg(i.krate()));
    let cfg = &v.krate(i.krate()).cfg;
    let off = |attrs: &[Token]| -> bool {
        if attrs.is_empty() {
            return false;
        }
        let mut x = attrs.to_vec();
        let n = x.len() as u32;
        x.extend([Token::ident(kw::USE), Token::ident(kw::STD), Token::punct(b';', false)]);
        outline(&mut x, &mut vec![], (0, n + 3), cfg).is_empty()
    };
    let mut out = vec![];
    for (n, x) in super::syntax::fields(v.item(i).kind, t, &off) {
        out.push((n, ty(a, &mut c, t, &x, None)?))
    }
    Ok(Out { val: Val::Fields(out.into(), hash_tokens(t, a.syms())), msgs: c.msgs.into() })
}
pub fn constant<'b>(a: &mut impl Ask<'b>, i: ItemId) -> R<Out> {
    let v = a.view();
    let t = v.body(i);
    // no parameters: whatever needs one is opaque
    let scope = v.item(i).scope;
    let mut c = Cx {
        owner: i,
        scope: v.lexical(scope),
        params: vec![],
        me: None,
        msgs: vec![],
        in_body: true,
        rings: vec![],
        bad: false,
    };
    let r = if v.item(i).kind == Kind::Static || matches!(v.item(scope).kind, Kind::Trait | Kind::Impl) || t.is_empty()
    {
        ConstVal::Opaque
    } else {
        eval(a, &mut c, t, &const_expr(t))?
    };
    c.rings.sort();
    c.rings.dedup();
    c.msgs.dedup();
    Ok(Out { val: Val::Const(r, c.rings.into()), msgs: c.msgs.into() })
}
pub fn import<'b>(a: &mut impl Ask<'b>, i: ItemId) -> R<Out> {
    let n = a.view().item(i).leaves.len();
    let mut msgs = vec![];
    let v = (0..n)
        .map(|l| {
            let leaf = &a.view().item(i).leaves[l];
            let last = leaf.path.last().copied().unwrap_or(kw::NONE);
            let r = if leaf.glob {
                [a.leaf((i, l as u16), Ns::T).into(), Box::default(), Box::default()]
            } else {
                [Ns::T, Ns::V, Ns::M].map(|ns| a.leaf((i, l as u16), ns).into())
            };
            if r.iter().all(|d: &Box<[Def]>| d.is_empty()) {
                msgs.push(Msg { in_body: false, tok: l as u32, say: Say::NoImport, name: last })
            }
            if r.iter().any(|d| d.len() > 1) {
                msgs.push(Msg { in_body: false, tok: l as u32, say: Say::Ambiguous, name: last })
            }
            r
        })
        .collect();
    Ok(Out { val: Val::Use(v), msgs: msgs.into() })
}

/// Everything a body names.
pub fn body<'b>(a: &mut impl Ask<'b>, i: ItemId) -> R<Out> {
    let v = a.view();
    let it = v.item(i);
    if it.flags & flag::HAS_BODY == 0 {
        return Ok(Out {
            val: Val::Body { entries: Box::default(), calls: Box::default(), text: 0, exists: false },
            msgs: Box::default(),
        });
    }
    let t = v.body(i);
    let mut c = whole_cx(a, i)?;
    let mut b = BodyOut { entries: vec![], calls: vec![], blocks: vec![], base: it.body.0, made: 0 };
    // blocks with items of their own, and those items, which are not part of this body
    let mut skips = vec![];
    fn walk(v: View, i: ItemId, base: u32, blocks: &mut Vec<(Range, ItemId)>, skips: &mut Vec<Range>) {
        for &k in &v.item(i).kids {
            let x = v.item(k);
            let r = |r: Range| (r.0 - base, r.1 - base);
            if x.kind == Kind::Block {
                blocks.push((r(x.whole), k));
                walk(v, k, base, blocks, skips)
            } else {
                skips.push(r(x.whole))
            }
        }
    }
    walk(v, i, it.body.0, &mut b.blocks, &mut skips);
    skips.retain(|s| (s.1 as usize) <= t.len());
    skips.sort();
    code(a, &mut c, &mut b, t, (0, t.len() as u32), &skips, None, 0)?;
    // the same thing named twice is one
    let mut seen = Set::default();
    b.entries.retain(|e| match e {
        Entry::Def(d) => seen.insert(fx((4, d, 0))),
        Entry::Assoc(t, n, l) => seen.insert(fx((5, t, (n, l)))),
        Entry::Method(n, l) => seen.insert(fx((9, n, l))),
        Entry::Const(i, _) => seen.insert(fx((8, i, 0))),
        Entry::Fields(i, _) => seen.insert(fx((7, i, 0))),
        Entry::Macro(d) => seen.insert(fx((6, d, 0))),
        _ => true,
    });
    let mut calls: Vec<Call> = vec![];
    for x in b.calls {
        if !calls.contains(&x) {
            calls.push(x)
        }
    }
    c.msgs.dedup();
    Ok(Out {
        val: Val::Body {
            entries: b.entries.into(),
            calls: calls.into(),
            text: hash_tokens(t, a.syms()),
            exists: true,
        },
        msgs: c.msgs.into(),
    })
}
struct BodyOut {
    entries: Vec<Entry>,
    calls: Vec<Call>,
    blocks: Vec<(Range, ItemId)>,
    base: u32,
    made: u32,
}

fn code<'b>(
    a: &mut impl Ask<'b>,
    c: &mut Cx,
    b: &mut BodyOut,
    t: &[Token],
    r: Range,
    skips: &[Range],
    at: Option<u32>,
    deep: u32,
) -> R<()> {
    let mut events = vec![];
    scan(t, r, skips, &mut |e| events.push(e));
    let v = a.view();
    let home = c.scope;
    for e in events {
        let tok = match &e {
            Event::Path(p, _) | Event::Macro(p, _) => p.tok,
            Event::Method(t, _) => *t,
        };
        // in what a macro made, the place of the call decides
        let here = at.unwrap_or(tok);
        let block = b
            .blocks
            .iter()
            .filter(|x| x.0 .0 <= here && here < x.0 .1)
            .max_by_key(|x| x.0 .0)
            .map(|x| x.1);
        c.scope = block.unwrap_or(home);
        match e {
            Event::Method(_, n) => {
                let m = a.methods(c.scope, n)?;
                if !m.is_empty() {
                    b.entries.push(Entry::Method(n, m.into()))
                }
            }
            Event::Path(p, after) => mention(a, c, b, t, &p, after, at)?,
            Event::Macro(p, inner) => {
                let one = p.start == Start::Plain && p.segs.len() == 1;
                let name = p.segs.last().map_or(kw::NONE, |s| s.name);
                let mut found: Vec<Def> = vec![];
                let mut stop;
                if one {
                    // before which item of the block? (stubs for derives stand elsewhere)
                    let before = |x: ItemId| {
                        v.item(x)
                            .kids
                            .iter()
                            .map(|k| v.item(*k))
                            .filter(|k| k.whole.0 - b.base < here)
                            .map(|k| k.pos + 1)
                            .max()
                            .unwrap_or(0)
                    };
                    let (d, s) = match block {
                        Some(x) => a.textual(x, Some(before(x)), name)?,
                        None => a.textual(c.owner, None, name)?,
                    };
                    found.extend(d.iter().map(|d| Def::item(*d)));
                    stop = s;
                    let mut s = Some(c.scope);
                    while let Some(x) = s
                        && !stop
                    {
                        found.extend(a.cell((x, Ns::M, name)).iter().map(|c| c.def));
                        stop = v.raw((x, Ns::M, name)).iter().any(|r| super::solve::written(&v, r.0, x));
                        s = v.outer(x)
                    }
                    let root = v.krate(c.owner.krate()).root;
                    if !stop && v.module(c.scope) != root {
                        found.extend(a.cell((root, Ns::M, name)).iter().map(|c| c.def))
                    }
                } else {
                    match path(a, c, t, &p, Ns::M, at)? {
                        Res::Def(d) => found.push(d),
                        Res::Ambiguous(_) => {
                            c.say(here, Say::AmbiguousMacro, name);
                            continue;
                        }
                        _ => {}
                    }
                }
                found.retain(|d| d.as_item().is_none_or(|i| v.item(i).kind == Kind::MacroDef));
                found.sort();
                found.dedup();
                let args = &t[inner.0 as usize..inner.1 as usize];
                match found[..] {
                    [] if one && std_macro(a.syms().text(name)) => {
                        builtin(a, c, b, name, args, here)?;
                        if name != kw::ENV && name != kw::LINE {
                            code(a, c, b, t, inner, skips, at, deep)?
                        }
                    }
                    [] => c.say(here, Say::NoMacro, name),
                    [d] => {
                        b.entries.push(Entry::Macro(d));
                        let Some(m) = d.as_item() else {
                            code(a, c, b, t, inner, skips, at, deep)?;
                            continue;
                        };
                        a.note(q::text(m));
                        b.made += 1;
                        if deep >= DEEPEST_MACRO || b.made > MOST_MACROS {
                            c.say(here, Say::TooDeep, name);
                            continue;
                        }
                        match rules::expand(v.body(m), args, v.krate(m.krate()).name) {
                            Some(x) => {
                                b.entries.push(Entry::Text(hash_tokens(&x, a.syms())));
                                code(a, c, b, &x, (0, x.len() as u32), &[], Some(here), deep + 1)?
                            }
                            None => c.say(here, Say::NoRule, name),
                        }
                    }
                    _ => c.say(here, Say::AmbiguousMacro, name),
                }
            }
        }
    }
    c.scope = home;
    Ok(())
}
/// The macros of `std` that look outside of the text.
fn builtin<'b>(a: &mut impl Ask<'b>, c: &mut Cx, b: &mut BodyOut, name: Sym, args: &[Token], here: u32) -> R<()> {
    let text = args
        .first()
        .filter(|t| t.t == T::Str)
        .map(|t| a.syms().text(Sym(t.val)).trim_matches('"').to_string());
    if name == kw::LINE {
        a.place(c.owner);
        let l = a.view().line(c.owner, b.base + here).1;
        b.entries.push(Entry::Text(l as u64))
    } else if let (kw::ENV, Some(n)) = (name, &text) {
        if !a.env(n) {
            c.say(here, Say::NoEnv, Sym(args[0].val))
        }
    } else if let (kw::INCLUDE_STR | kw::INCLUDE_BYTES, Some(n)) = (name, &text) {
        let v = a.view();
        let mut m = v.module(c.scope);
        while v.item(m).place.as_ref().unwrap().file.is_none() {
            m = v.item(m).scope
        }
        a.place(m); // the same module may have its text in another file
        let file = v.item(m).place.as_ref().unwrap().file.clone().unwrap();
        let mut dir: Vec<&str> = file.split('/').collect();
        dir.pop();
        for s in n.split('/') {
            match s {
                "" | "." => {}
                ".." => {
                    dir.pop();
                }
                s => dir.push(s),
            }
        }
        match a.file(&dir.join("/")) {
            Some(h) => b.entries.push(Entry::Text(h)),
            None => c.say(here, Say::NoFile, Sym(args[0].val)),
        }
    }
    Ok(())
}
/// The arguments of a callee: as many as are given; else the parameters of the caller in order; else nothing.
fn fill<'b>(a: &mut impl Ask<'b>, given: &[Ty], n: usize, mine: usize, from: usize, out: &mut Vec<Ty>) {
    for k in 0..n {
        let t = if given.len() == n {
            given[k]
        } else if from + k < mine {
            a.ty(TyKind::Param((from + k) as u32))
        } else {
            a.ty(TyKind::Tuple(Box::default()))
        };
        out.push(t)
    }
}
fn mention<'b>(
    a: &mut impl Ask<'b>,
    c: &mut Cx,
    b: &mut BodyOut,
    t: &[Token],
    p: &PathAst,
    after: After,
    at: Option<u32>,
) -> R<()> {
    let v = a.view();
    let here = at.unwrap_or(p.tok);
    let single = p.start == Start::Plain && p.segs.len() == 1 && p.of.is_none();
    let first = p.segs[0].name;
    let small = a.syms().text(first).starts_with(|c: char| c.is_lowercase() || c == '_');
    if single && small && after != After::Call {
        return Ok(());
    }
    let ns = if after == After::Struct { Ns::T } else { Ns::V };
    let mut r = path(a, c, t, p, ns, at)?;
    if matches!(r, Res::None(k) if k + 1 == p.segs.len()) {
        let q = path(a, c, t, p, if ns == Ns::V { Ns::T } else { Ns::V }, at)?;
        if !matches!(q, Res::None(_)) {
            r = q
        }
    }
    let given = args(a, c, t, &p.segs.last().unwrap().args, at)?;
    let mine = c.params.len();
    match r {
        Res::None(k) => {
            if !(single && small) {
                c.say(here, Say::NoName, p.segs.get(k).map_or(first, |s| s.name))
            }
        }
        Res::Ambiguous(k) => c.say(here, Say::Ambiguous, p.segs[k].name),
        Res::Ty(_) => {}
        Res::Def(d) => {
            b.entries.push(Entry::Def(d));
            let Some(i) = d.as_item() else { return Ok(()) };
            match v.item(i).kind {
                Kind::Const if !matches!(v.item(v.item(i).scope).kind, Kind::Trait | Kind::Impl) => {
                    let x = a.constant(i)?.unwrap_or(ConstVal::Bad);
                    b.entries.push(Entry::Const(i, x))
                }
                Kind::Struct | Kind::Union if after != After::Nothing => {
                    let h = a.fields(i)?;
                    b.entries.push(Entry::Fields(i, h))
                }
                Kind::Variant if after != After::Nothing => {
                    let e = v.item(i).scope;
                    let h = a.fields(e)?;
                    b.entries.push(Entry::Fields(e, h))
                }
                Kind::Fn if after == After::Call => {
                    let s = v.item(i).scope;
                    if v.item(s).kind == Kind::Trait {
                        let me = a.ty(TyKind::Infer);
                        b.calls.push(Call::Trait(me, v.item(i).name, [i].into()));
                        return Ok(());
                    }
                    let n = a.sig(i)?.map_or(0, |s| s.params.len());
                    let mut g = vec![];
                    fill(a, &given, n, mine, 0, &mut g);
                    b.calls.push(Call::Item(i, g.into()));
                }
                _ => {}
            }
        }
        Res::Assoc(t, name) => {
            let k = a.types().kind(t);
            let mut own = vec![];
            if let TyKind::Adt(d, _) = k {
                own = a.inherent(*d, name);
                own.sort()
            }
            let mut found = own.clone();
            if own.is_empty() {
                for &m in a.methods(c.scope, name)? {
                    let tr = Def::item(v.item(m).scope);
                    let fits = match k.head() {
                        Some(h) if !matches!(k, TyKind::Infer | TyKind::Opaque | TyKind::Bad | TyKind::Proj(..)) => {
                            !a.impls(tr, h).is_empty() || !a.impls(tr, BLANKET).is_empty()
                        }
                        _ => true,
                    };
                    if fits {
                        found.push(m)
                    }
                }
            }
            b.entries.push(Entry::Assoc(t, name, found.clone().into()));
            if after != After::Call {
                return Ok(());
            }
            for i in own.iter().copied().filter(|i| v.item(*i).kind == Kind::Fn) {
                let all = a.sig(i)?.map_or(0, |s| s.params.len());
                let outer = a.header(v.item(i).scope)?.map_or(0, |s| s.params.len());
                let TyKind::Adt(_, targs) = k else { continue };
                let mut g = vec![];
                fill(a, targs, outer, mine, 0, &mut g);
                fill(a, &given, all.saturating_sub(outer), mine, outer, &mut g);
                b.calls.push(Call::Item(i, g.into()));
            }
            if own.is_empty() && !found.is_empty() {
                b.calls.push(Call::Trait(t, name, found.into()))
            }
        }
    }
    Ok(())
}

/// Code for one function with all types known. `code` stands for the bytes.
pub fn instance<'b>(a: &mut impl Ask<'b>, i: ItemId, args: &[Ty]) -> R<Out> {
    let v = a.view();
    if args.iter().any(|t| a.types().deep(*t) > DEEPEST_TYPE) {
        return Ok(Out {
            val: Val::Inst { code: 0, callees: Box::default() },
            msgs: [Msg { in_body: false, tok: 0, say: Say::TooDeep, name: v.item(i).name }].into(),
        });
    }
    let Val::Body { entries, calls, text, .. } = a.body(i)? else {
        unreachable!()
    };
    let mut h = *text;
    for e in entries {
        match e {
            Entry::Const(_, ConstVal::Int(n)) => h = fx((h, *n)),
            Entry::Fields(_, x) | Entry::Text(x) => h = fx((h, x)),
            _ => {}
        }
    }
    let mut callees = vec![];
    for x in calls {
        match x {
            Call::Item(f, g) => {
                let g = g.iter().map(|t| subst(a, *t, args)).collect();
                callees.push(a.inst(*f, g))
            }
            Call::Trait(t, name, items) => {
                let t = subst(a, *t, args);
                let k = a.types().kind(t);
                let Some(head) = k.head() else { continue };
                let mut fit = vec![];
                for m in items {
                    let tr = Def::item(v.item(*m).scope);
                    for x in a.impls(tr, head).iter().chain(a.impls(tr, BLANKET)) {
                        fit.push((*m, *x))
                    }
                }
                let [(m, x)] = fit[..] else { continue };
                let unit = a.ty(TyKind::Tuple(Box::default()));
                if let Some(f) = a.member(x, Ns::V, *name).into_iter().find(|f| v.item(*f).kind == Kind::Fn) {
                    let outer = a.header(x)?.map_or(0, |s| s.params.len());
                    let all = a.sig(f)?.map_or(0, |s| s.params.len());
                    let parts: &[Ty] = if let TyKind::Adt(_, p) = k { p } else { &[] };
                    let g = (0..all)
                        .map(|n| {
                            if n < outer && parts.len() == outer {
                                parts[n]
                            } else {
                                unit
                            }
                        })
                        .collect();
                    callees.push(a.inst(f, g));
                } else if v.item(m).kind == Kind::Fn && matches!(a.body(m)?, Val::Body { exists: true, .. }) {
                    let all = a.sig(m)?.map_or(0, |s| s.params.len());
                    callees.push(a.inst(m, (0..all).map(|n| if n == 0 { t } else { unit }).collect()));
                }
            }
        }
    }
    callees.sort();
    callees.dedup();
    Ok(Out { val: Val::Inst { code: h, callees: callees.into() }, msgs: Box::default() })
}

/// The traits whose methods can be called in a scope: those its names lead to, and of the scopes around it.
pub fn traits<'b>(a: &mut impl Ask<'b>, m: ItemId) -> R<Out> {
    let v = a.view();
    let mut names: Vec<Sym> = vec![];
    let (mut todo, mut seen) = (vec![m], vec![m]);
    while let Some(s) = todo.pop() {
        a.note(q::decls(s));
        let Some(n) = v.names(s) else { continue };
        for ((ns, name), at) in &n.raw {
            if *ns == Ns::Import || *ns == Ns::T && at.iter().any(|i| v.item(i.0).kind == Kind::Trait) {
                names.push(*name)
            }
        }
        if matches!(v.item(s).kind, Kind::Mod | Kind::Block) {
            for g in a.globs(s) {
                if !seen.contains(&g) {
                    seen.push(g);
                    todo.push(g)
                }
            }
        }
    }
    names.sort();
    names.dedup();
    let mut out = vec![];
    for n in names {
        let c = a.cell((m, Ns::T, n));
        let is_trait = |d: Def| d.as_item().filter(|i| v.item(*i).kind == Kind::Trait);
        if n == kw::UNDERSCORE {
            out.extend(c.iter().filter_map(|c| is_trait(c.def)))
        } else if let Pick::One(d) = pick(&c, |_| true) {
            out.extend(is_trait(d))
        }
    }
    if let Some(o) = v.outer(m) {
        out.extend_from_slice(a.traits(o)?)
    }
    out.sort();
    out.dedup();
    Ok(Out { val: Val::Traits(out.into()), msgs: Box::default() })
}
pub fn methods<'b>(a: &mut impl Ask<'b>, m: ItemId, n: Sym) -> R<Out> {
    let mut out = vec![];
    for t in a.traits(m)? {
        out.extend(a.member(*t, Ns::V, n))
    }
    out.sort();
    out.dedup();
    Ok(Out { val: Val::Methods(out.into()), msgs: Box::default() })
}

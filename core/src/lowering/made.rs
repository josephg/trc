//! Bodies that nobody has written: those of `#[derive(..)]`, constructors as fns, the four fns of the allocator, and
//! what a program begins with. Each is a text in Rust, which goes the same way as all others.
use super::*;
use crate::attr::{PACKED, UNION};
use crate::door::tokens;
use crate::glob::BENCH;
use derust_body::items as bi;
use derust_body::token::{self as body, Kind, Symbols, Text, Tok, NO_MARK};
use std::fmt::Write;

/// Within such a text, core.
pub(super) const CORE: &str = "__core";

pub struct Made {
    /// The names of its parameters.
    pub params: Vec<String>,
    pub text: String,
    /// What names mean that nothing in the program is called.
    pub names: Vec<(String, bi::Def)>,
}
impl Made {
    /// A body for so many parameters that ends in a panic with this text.
    pub fn panics(params: usize, says: &str) -> Made {
        Made {
            params: vec!["_".into(); params],
            text: format!("{{ {CORE}::panicking::panic({says:?}) }}"),
            names: vec![],
        }
    }
    /// As the reader wants it, all at token `at`.
    pub fn tokens(&self, g: &G, at: u32, to: &mut Text) {
        *to = Text::default();
        for param in &self.params {
            cut(g, at, param, &mut to.params);
            to.params.push(body::END);
        }
        cut(g, at, &self.text, &mut to.toks);
    }
}
/// Cuts `text` into tokens of today's names and literals.
pub(super) fn cut(g: &G, at: u32, text: &str, to: &mut Vec<Tok>) {
    let mut symbols = Symbols::default();
    let mut toks = vec![];
    body::lex(text, 0, &mut symbols, &mut toks).unwrap_or_else(|(_, why)| panic!("{why} in a made text: {text}"));
    to.extend(toks.into_iter().map(|tok| {
        let spelling = symbols.text(tok.sym);
        let sym = match tok.kind {
            Kind::Int => tokens::number(spelling.parse().expect("made texts have small numbers")),
            Kind::Str => match symbols.literal(tok.sym) {
                Literal::Str(is) => tokens::literal(tok_of_text(g, is)),
                _ => unreachable!("it was cut as a text"),
            },
            _ if spelling == CORE => tokens::name(g.crates[0].dollar),
            _ if spelling.starts_with(|c: char| c == '_' || c.is_alphabetic()) => {
                tokens::name(g.syms.find(spelling).or_else(|| g.new_name(spelling)).expect("it is a name"))
            }
            _ => tok.sym,
        };
        Tok { kind: tok.kind, mark: NO_MARK, at, sym }
    }));
}
fn tok_of_text(g: &G, text: &str) -> u32 {
    tok(k::STR, g.new_str(text.as_bytes()))
}

/// A struct, or a variant of an enum, as `Self { a: x, .. }`.
struct Shape<'g> {
    path: String,
    name: &'g str,
    is_named: bool,
    fields: Vec<String>,
    /// Its first field.
    first: FieldId,
}
impl Shape<'_> {
    /// Its fields as the variables `{by}0`, `{by}1` ..
    fn pattern(&self, by: &str) -> String {
        self.with(|n, _| format!("{by}{n}"))
    }
    fn with(&self, value: impl Fn(usize, &str) -> String) -> String {
        let fields: Vec<String> = self
            .fields
            .iter()
            .enumerate()
            .map(|(n, name)| format!("{name}: {}", value(n, name)))
            .collect();
        format!("{} {{ {} }}", self.path, fields.join(", "))
    }
}

/// Something that is called, as the first type parameter, and what it takes as those behind.
struct Callee {
    /// Its type: the parameter, or a box with that in it, also behind references.
    is: Ty,
    of: Vec<Ty>,
    takes: Vec<Ty>,
    bounds: Vec<Bound>,
}
impl Callee {
    fn new(g: &G, t: Ty, takes: Ty) -> Callee {
        let (mut inner, mut references) = (t, vec![]);
        while mods(inner) != 0 {
            let (kind, to) = g.deref(inner);
            references.push(kind);
            inner = to;
        }
        // The reader has to know of a box, as a call by value leaves its memory to free.
        let (is, t) = match g.itself(inner) {
            Some(Tk::App(a, l)) if g.is_box(inner) => {
                let mut args = g.list(l).to_vec();
                args[0] = Ty::param(0);
                let whole = g.intern_app(a, &args);
                (references.iter().rev().fold(whole, |to, kind| g.ptr_to(to, *kind)), g.boxed(inner))
            }
            _ => (Ty::param(0), t),
        };
        let mut of = vec![t];
        of.extend(g.tuple_of(takes));
        let takes = (1..of.len() as u32).map(Ty::param).collect();
        Callee { is, of, takes, bounds: vec![] }
    }
    /// What leads from it to what is in the box: a box itself would only be called by the impl that comes here again.
    fn star(&self, g: &G) -> String {
        if self.is.is_param() {
            return String::new();
        }
        let mut references = 0;
        let mut inner = self.is;
        while mods(inner) != 0 {
            inner = g.deref(inner).1;
            references += 1;
        }
        "*".repeat(references + 1)
    }
    /// What it takes, as one type: an empty list of arguments is another one than `()`.
    fn tuple(&self, g: &G) -> Ty {
        if self.takes.is_empty() {
            t::UNIT
        } else {
            g.intern_tuple(&self.takes)
        }
    }
    /// The same for one that is called by a trait `AsyncFn`: what it gives is one more parameter.
    fn gives(&mut self, g: &G, by: CallBy) -> Ty {
        let (_, _, gives) = g
            .async_callable(self.of[0], by)
            .or_else(|| g.callable(self.of[0]))
            .expect("it is called");
        let args = g.intern_tuple(&[Ty::param(0), self.tuple(g)]);
        let ty = Ty::param(self.of.len() as u32);
        self.of.push(gives);
        self.bounds.push(Bound { tr: by.trait_id().into(), args });
        self.bounds
            .push(Bound { tr: crate::keys::Asks::item(OUTPUT), args: g.intern_tuple(&[g.proj_ty(OUTPUT, g.tuple_of(args)), ty]) });
        ty
    }
    /// It is called by this method of the `Fn` traits. What it gives then. One that can be called again is, also where
    /// it is called by value, and is dropped like all else.
    fn meets(&mut self, g: &G, by: CallBy) -> Ty {
        let own = g.callable(self.of[0]).map(|called| called.0);
        let by = own.filter(|_| by == CallBy::FnOnce).unwrap_or(by);
        let args = g.intern_tuple(&[Ty::param(0), self.tuple(g)]);
        self.bounds.push(Bound { tr: by.trait_id().into(), args });
        g.proj_ty(OUTPUT, g.tuple_of(args))
    }
}

impl Fx<'_> {
    /// The body of `FSHIM` or, if `once`, of `FONCE`, by which a callable value is called whose address is known: for
    /// pointers to fns and tables of objects. `of`: its type; for one that has `Fn` by an impl of the program also
    /// what it takes, as a tuple, and which of the traits is meant.
    pub fn shim(&mut self, once: bool, of: &[Ty]) {
        let g = self.g;
        let t = of[0];
        let (by, takes) = match of {
            [_, takes, by] => (CallBy::of_tag(*by), *takes),
            _ => match g.callable(t) {
                Some((by, takes, _)) => (Some(by).filter(|_| !once), takes),
                None => fail(0, format!("`{}` cannot be called", g.tyname(t))),
            },
        };
        let t = if by.is_none() || by == Some(CallBy::FnOnce) {
            g.whole_closure(t)
        } else {
            t
        };
        let mut callable = Callee::new(g, t, takes);
        let mut params = vec![g.ptr_to(callable.is, MPTR)];
        params.extend(&callable.takes);
        let names: Vec<String> = (0..params.len()).map(|n| format!("a{n}")).collect();
        let args = names[1..].join(", ");
        let by = by.unwrap_or(CallBy::FnOnce);
        let text = match by {
            // A call would come back here.
            _ if of.len() == 3 => {
                let star = callable.star(g);
                let (method, me) = match by {
                    CallBy::Fn => ("Fn::call", format!("&*{star}a0")),
                    CallBy::FnMut => ("FnMut::call_mut", format!("&mut *{star}a0")),
                    CallBy::FnOnce => ("FnOnce::call_once", format!("{star}{CORE}::ptr::read(a0)")),
                };
                let comma = if params.len() > 1 { "," } else { "" };
                format!("{{ unsafe {{ {CORE}::ops::{method}({me}, ({args}{comma})) }} }}")
            }
            CallBy::FnOnce => {
                format!("{{ let mut f = unsafe {{ {CORE}::ptr::read(a0) }}; ({}f)({args}) }}", callable.star(g))
            }
            _ => format!("{{ unsafe {{ (*{}a0)({args}) }} }}", callable.star(g)),
        };
        let gives = callable.meets(g, by);
        let made = Made { params: names, text, names: vec![] };
        // A fn that asks for its caller sees the method of the trait.
        let at = g.place_of_method(t, by);
        self.text_of_made(&params, gives, &made, (&callable.of, &callable.bounds), Some(at))
    }
    /// The body of `FSPREAD`: a method of `Fn` and its kind for a callable value, whose arguments come in a tuple.
    pub fn spread(&mut self, of: &[Ty]) {
        let g = self.g;
        let (t, takes, by) = (of[0], of[1], CallBy::of_tag(of[2]).unwrap_or(CallBy::FnOnce));
        let by_async = of.len() > 3;
        let t = if by_async && by != CallBy::FnOnce {
            t
        } else {
            g.whole_closure(t)
        };
        let mut callable = Callee::new(g, t, takes);
        let me = match by {
            CallBy::Fn => g.ptr_to(callable.is, REF),
            CallBy::FnMut => g.ptr_to(callable.is, MUTREF),
            CallBy::FnOnce => callable.is,
        };
        let args: Vec<String> = (0..callable.takes.len()).map(|n| format!("a1.{n}")).collect();
        let gives = if by_async {
            callable.gives(g, by)
        } else {
            callable.meets(g, by)
        };
        let through = if by == CallBy::FnOnce { "" } else { "*" };
        let made = Made {
            params: vec!["mut a0".into(), "a1".into()],
            text: format!("{{ ({}{through}a0)({}) }}", callable.star(g), args.join(", ")),
            names: vec![],
        };
        let takes = callable.tuple(g);
        self.text_of_made(&[me, takes], gives, &made, (&callable.of, &callable.bounds), None);
        // What it calls is told the place of whoever calls this, or else that of the method.
        if g.asks_for_caller(t) {
            (self.b.track, self.b.def) = (true, g.place_of_method(t, by));
        }
    }
    /// The body of `FCORO`: drops the coroutine of type `t` behind a pointer. It is called once more, and its number
    /// says why: see `states.rs` of `core/lower`.
    pub fn drop_coroutine(&mut self, t: Ty) {
        let g = self.g;
        let (row, around) = g.coro(t).expect("it is one");
        let row = &g.clos[row];
        let field = row.st.peek();
        let bytes = g.layout(g.list(row.caps.peek())[field as usize]).size;
        let (offset, bits) = (g.field_off(t, field), 8 * bytes);
        let highest = 1u64 << (bits - 1);
        let kind = row.kind.peek();
        let tr = self.lang_tr(G::flow_tr(kind));
        let me = Ty::param(0);
        let (mut of, mut args) = (vec![t], me);
        // It looks at nothing that it is given.
        let pinned = format!("{CORE}::pin::Pin::new_unchecked(&mut *a0)");
        let context = format!("&mut *{CORE}::ptr::dangling_mut::<{CORE}::task::Context<'_>>()");
        let call = match kind {
            CloKind::Gen => format!("{CORE}::iter::Iterator::next(&mut *a0)"),
            CloKind::AsyncGen => format!("{CORE}::async_iter::AsyncIterator::poll_next({pinned}, {context})"),
            _ if kind.is_coroutine() => {
                of.push(g.subst(g.pair(row.params.peek()).1, g.tuple_of(around)));
                args = g.intern_tuple(&[me, Ty::param(1)]);
                let nothing = format!("{CORE}::mem::MaybeUninit::uninit().assume_init()");
                format!("{CORE}::ops::Coroutine::resume({pinned}, {nothing})")
            }
            _ => format!("{CORE}::future::Future::poll({pinned}, {context})"),
        };
        let text = format!(
            "{{ unsafe {{ let number = (a0 as *mut u8).add({offset}) as *mut u{bits}; *number |= {highest}; \
             {CORE}::mem::forget({call}); }} }}"
        );
        let made = Made { params: vec!["a0".into()], text, names: vec![] };
        let bounds = [Bound { tr: tr.into(), args }];
        self.text_of_made(&[g.ptr_to(me, MPTR)], t::UNIT, &made, (&of, &bounds), None)
    }
    /// The body of trait's fn `f` for whoever has the address of one that is called through a table.
    pub fn thunk(&mut self, f: FnId, params: &[Ty], ret: Ty) {
        let names: Vec<String> = (0..params.len()).map(|n| format!("a{n}")).collect();
        let text = format!("{{ unsafe {{ __f({}) }} }}", names.join(", "));
        let of = vec![("__f".into(), bi::Def::Fn(ids::FnId(f.bits())))];
        self.text_of_made(params, ret, &Made { params: names, text, names: of }, (&[], &[]), None)
    }
}

impl G {
    /// The text of `f`, if nobody has written one.
    pub fn made_body(&self, f: FnId) -> Option<Made> {
        let fun = &self.fns[f];
        if fun.is_written() {
            return None;
        }
        let numbered = |count: usize| (0..count).map(|n| format!("a{n}")).collect::<Vec<_>>();
        let params = numbered(self.list(fun.params).len());
        let of_fn = |f: FnId| bi::Def::Fn(ids::FnId(f.bits()));
        Some(match fun.code.get() {
            FnCode::Constructor(x) => {
                let shape = self.shape_of(x);
                let text = format!("{{ {} }}", shape.with(|n, _| format!("a{n}")));
                Made { params, text, names: vec![] }
            }
            FnCode::NoAlloc => Made { params, text: "{ }".into(), names: vec![] },
            FnCode::Alloc(which) => self.made_alloc(which as usize, params),
            FnCode::AllocFailed => Made {
                text: format!("{{ unsafe {{ __handler({CORE}::alloc::Layout::from_size_align_unchecked(a0, a1)) }} }}"),
                params,
                names: vec![("__handler".into(), of_fn(self.oom_handler().expect("else it is not made")))],
            },
            FnCode::Start(_) => {
                let mut names = vec![];
                let mut text = "{ ".to_string();
                self.made_early(&params, &mut text, &mut names);
                let run = if self.testing.peek() {
                    self.made_tests(&mut text, &mut names)
                } else if self.procmac.peek() {
                    self.made_macros(&mut text, &mut names)
                } else {
                    // `main` may be one of another crate.
                    let start = self.start.peek().expect("this is it");
                    let mut others = FnId::at(0).run(start.bits()).rev();
                    others.find(|f| self.fns[*f].sig == fun.sig).expect("`main` has the same place")
                };
                let Some(start) = self.real_std("rt", "lang_start", 1) else {
                    fail(fun.sig, "derust can't compile this yet: a program without the real std")
                };
                names.push(("__start".into(), of_fn(FnId::of(start))));
                names.push(("__run".into(), of_fn(run)));
                // With WASI the arguments do not come this way.
                let args = if params.is_empty() {
                    format!("0, {CORE}::ptr::null()")
                } else {
                    params.join(", ")
                };
                _ = write!(text, "__start(__run, {args}, 0) }}");
                Made { params, text, names }
            }
            _ if fun.derived() => self.made_derive(f),
            _ => return None,
        })
    }

    /// Calls the fns in statics like `#[link_section = ".init_array"] static F: extern "C" fn() = f;` with what the
    /// program is called with. The loader would do so, but then each format of programs would need such a table.
    fn made_early(&self, params: &[String], text: &mut String, names: &mut Vec<(String, bi::Def)>) {
        let mut all = self.firsts.lock().unwrap().clone();
        all.retain(|(_, rank)| *rank >= crate::linknames::FIRST);
        // A linker takes those of the program first, then those of what it stands on.
        all.sort_by_key(|(id, rank)| (*rank, std::cmp::Reverse(self.crate_of(self.consts[*id].module)), *id));
        let types = if params.is_empty() { "" } else { "isize, *const *const u8" };
        for (n, (id, _)) in all.into_iter().enumerate() {
            let row = &self.consts[id];
            let size = self.layout(row.ty.peek()).size;
            if mods(row.ty.peek()) == 0 && self.hasp(row.ty.peek()) || size % self.pw != 0 {
                fail(row.tok, "derust can't compile this yet: a static of this type with code that runs before `main`");
            }
            names.push((format!("__early{n}"), bi::Def::Const(ids::ConstId(id.bits()))));
            // One fn pointer, or an array of them.
            for i in 0..size / self.pw {
                _ = write!(
                    text,
                    "unsafe {{ (*(&raw const __early{n} as *const unsafe extern \"C\" fn({types})).add({i}))({}) }}; ",
                    params.join(", ")
                );
            }
        }
    }

    /// `__rust_alloc` and its kind, by the program's own allocator or that of std.
    fn made_alloc(&self, which: usize, params: Vec<String>) -> Made {
        let bits = |name: &str| format!("{CORE}::mem::transmute({name})");
        let own = self.galloc.load(std::sync::atomic::Ordering::Relaxed);
        if own == 0 {
            let name = ["__rdl_alloc", "__rdl_dealloc", "__rdl_realloc", "__rdl_alloc_zeroed"][which];
            let std = self.symbol_fn(name).expect("std has it");
            let args: Vec<String> = params.iter().map(|name| bits(name)).collect();
            let text = format!("{{ unsafe {{ __std({}) }} }}", args.join(", "));
            return Made { params, text, names: vec![("__std".into(), bi::Def::Fn(ids::FnId(std.bits())))] };
        }
        let takes_pointer = which == 1 || which == 2;
        let first = usize::from(takes_pointer);
        let layout = format!(
            "{CORE}::alloc::Layout::from_size_alignment_unchecked({}, {})",
            bits(&params[first]),
            bits(&params[first + 1])
        );
        let mut args = vec!["&__own".to_string()];
        args.extend(takes_pointer.then(|| bits("a0")));
        args.push(layout);
        args.extend((which == 2).then(|| "a3".to_string()));
        let name = ["alloc", "dealloc", "realloc", "alloc_zeroed"][which];
        let text = format!("{{ unsafe {{ {CORE}::alloc::GlobalAlloc::{name}({}) }} }}", args.join(", "));
        Made { params, text, names: vec![("__own".into(), bi::Def::Const(ids::ConstId(own)))] }
    }

    /// The program of `--test`, with the crate `test` of the library: what is called here is in `lib/test_main.rs`.
    fn made_tests(&self, text: &mut String, names: &mut Vec<(String, bi::Def)>) -> FnId {
        let of = |name: &str| self.fn_of_support("derust_tests", name);
        names.push(("__add".into(), bi::Def::Fn(ids::FnId(of("add").bits()))));
        names.push(("__bench".into(), bi::Def::Fn(ids::FnId(of("bench").bits()))));
        for (n, test) in self.test_fns().iter().enumerate() {
            names.push((format!("__t{n}"), bi::Def::Fn(ids::FnId(test.f.bits()))));
            let add = if test.flags & BENCH != 0 { "__bench" } else { "__add" };
            let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            _ = write!(
                text,
                "{add}(__t{n}, {:?}, {}, {:?}, {:?}, {:?}, {}, {}, {}); ",
                test.name,
                test.flags,
                said(&test.why),
                said(&test.expected),
                test.file,
                test.line,
                test.col,
                test.end
            );
        }
        of("run")
    }

    /// The program of a crate of macros: see `lib/pm_main.rs`.
    fn made_macros(&self, text: &mut String, names: &mut Vec<(String, bi::Def)>) -> FnId {
        let of = |name: &str| self.fn_of_support("derust_macros", name);
        let kinds = ["", "bang", "attribute", "derive"];
        for name in ["table", "bang", "attribute", "derive"] {
            names.push((format!("__{name}"), bi::Def::Fn(ids::FnId(of(name).bits()))));
        }
        let edition = &self.crates.last().expect("the program is one").edition;
        let mut table = format!("derust proc-macro 1\nedition {edition}\n");
        let all = self.mac_fns();
        for x in &all {
            _ = write!(table, "{} {}", kinds[x.kind as usize], x.name);
            for helper in &x.helpers {
                _ = write!(table, " {helper}");
            }
            table.push('\n');
        }
        // Who looks into the file finds its end by the zero.
        _ = write!(text, "__table({:?}.trim_end_matches(\"\\0\")); ", format!("{table}\0"));
        for (n, x) in all.iter().enumerate() {
            names.push((format!("__m{n}"), bi::Def::Fn(ids::FnId(x.f.bits()))));
            _ = write!(text, "__{}(__m{n}, {:?}); ", kinds[x.kind as usize], x.name);
        }
        of("serve")
    }
    /// A fn of one of the crates that come with this compiler.
    fn fn_of_support(&self, krate: &str, name: &str) -> FnId {
        let of = self.crates.iter().find(|c| c.name == krate && c.metadata == "std");
        fmtc::fn_named(self, of.map_or(ModId::TOP, |c| c.root), name)
    }

    fn shape_of(&self, x: Def) -> Shape<'_> {
        let (path, name, kind, first, count) = if dk(x) == d::VARIANT {
            let v = &self.variants[VariantId::of(x)];
            (format!("Self::{}", self.written_name(v.name)), v.name, v.kind, v.fields, v.nfields)
        } else {
            let a = &self.adts[AdtId::of(x)];
            ("Self".into(), a.name, a.kind, a.fields, a.nfields)
        };
        let is_named = !matches!(kind, crate::glob::Form::Tuple | crate::glob::Form::Unit);
        let fields = self.fields.slice(first, count as usize).iter().enumerate();
        let fields = fields.map(|(n, f)| {
            if is_named {
                self.written_name(f.name)
            } else {
                n.to_string()
            }
        });
        Shape { path, name: self.name(name), is_named, fields: fields.collect(), first }
    }
    /// With `r#`, if it is a word of the language.
    fn written_name(&self, name: u32) -> String {
        let name = self.name(name);
        let mut toks = vec![];
        let is_name = body::lex(name, 0, &mut Symbols::default(), &mut toks).is_ok()
            && toks.first().is_some_and(|tok| tok.kind == Kind::Ident);
        format!("{}{name}", if is_name { "" } else { "r#" })
    }

    /// The type that `f` is derived for.
    fn derives_for(&self, f: FnId) -> AdtId {
        let (Tk::Struct(of) | Tk::Enum(of) | Tk::App(of, _)) = self.look(self.fns[f].self_ty) else {
            unreachable!("only a struct, enum or union derives")
        };
        of
    }
    /// Constants and lifetimes are none.
    fn has_type_parameters(&self, a: &crate::glob::Adt) -> bool {
        let mut any = false;
        if a.gt & !GC != 0 {
            self.generics(a.gt, |_, at| any |= self.tok(at - 1) != kw(s::CONST));
        }
        any
    }
    /// Where the trait is named that `f` is derived by.
    pub fn derive_of(&self, f: FnId) -> u32 {
        let a = &self.adts[self.derives_for(f)];
        let of = match self.fns[f].home.get() {
            Home::Impl(of) => self.timpls[of].tr,
            // There are no impls of it: see `derives::asks`.
            Home::Trait(_) | Home::Own => CLONE,
        };
        crate::attr::derive_at(self, crate::attr::name_at(self, a), self.traits[of].name)
    }
    /// The order in which a derived `==` looks at the fields: first those whose type is the name of a number, `bool`,
    /// `char` or `()` as it is written, whatever that stands for, or a pointer
    /// to one. rustc: `maybe_scalar`.
    fn order_of_equal(&self, a: &crate::glob::Adt, x: &Shape) -> Vec<usize> {
        let is_name = |name: &str| {
            const NAMES: [&str; 16] = [
                "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "f16", "f32", "f64", "f128",
                "char", "bool",
            ];
            NAMES.contains(&name)
        };
        let count = x.fields.len();
        let mut order: Vec<usize> = (0..count).collect();
        // Most types need no look at the text.
        let may_be_first = |n: &usize| {
            let mut ty = self.fields[x.first.nth(*n as u32)].ty;
            while is_ptr(ty) {
                ty = self.deref(ty).1;
            }
            ty == t::UNIT || is_name(&self.tyname(ty))
        };
        if order.is_sorted_by_key(|n| !may_be_first(n)) {
            return order;
        }
        let is_first = |n: &usize| {
            let at = x.first.bits() - a.f0.bits() + *n as u32;
            let mut at = crate::attr::field_at(self, a, at).1;
            let is_before = |tok: u32| {
                matches!(tok.kind(), k::NTO | k::AND | k::ANDAND | k::STAR | k::LIFE)
                    || tok == kw(s::MUT)
                    || tok == kw(s::CONST)
            };
            while is_before(self.tok(at)) {
                at += 1;
            }
            let tok = self.tok(at);
            let ends = !matches!(self.tok(at + 1).kind(), k::PATH | k::LT | k::BANG);
            tok.kind() == k::IDENT && ends && is_name(self.name(tok.payload()))
                || tok.kind() == k::LP && tok.payload() == 1
        };
        order.sort_by_cached_key(|n| !(may_be_first(n) && is_first(n)));
        order
    }

    fn made_derive(&self, f: FnId) -> Made {
        let fun = &self.fns[f];
        let a = &self.adts[self.derives_for(f)];
        let shapes: Vec<Shape> = if a.is_enum() {
            a.variants.run(a.nvariants).map(|v| self.shape_of(v.def())).collect()
        } else {
            vec![self.shape_of(mkdef(d::CTOR, self.derives_for(f).bits()))]
        };
        let is_packed = a.repr & PACKED != 0;
        // What a packed one has may lie where no reference can lead, so its fields are copied out.
        let look = |name: &str| {
            if is_packed {
                format!("*{name}")
            } else {
                name.to_string()
            }
        };
        let part = |name: String| if is_packed { format!("(&{name})") } else { name };
        let cmp = format!("{CORE}::cmp");
        let variant = |name: &str| format!("{CORE}::intrinsics::discriminant_value({name})");
        let name = self.name(fun.name);
        let (params, text): (&[&str], String) = match name {
            "clone" => {
                let is_plain = a.derive >> COPY.bits() & 1 != 0 && a.np == 0;
                let clone = |n: usize, _: &str| format!("{CORE}::clone::Clone::clone({})", part(format!("a{n}")));
                let arms = shapes.iter().map(|x| format!("{} => {},", x.pattern("a"), x.with(clone)));
                let text = if is_plain || a.repr & UNION != 0 {
                    "{ *self }".into()
                } else if shapes.is_empty() {
                    "{ match *self {} }".into()
                } else {
                    format!("{{ match {} {{ {} }} }}", look("self"), arms.collect::<String>())
                };
                (&["self"], text)
            }
            "default" => {
                let chosen = a
                    .is_enum()
                    .then(|| a.variants.run(a.nvariants).position(|v| self.variants[v].dflt));
                let x = &shapes[chosen.flatten().unwrap_or(0)];
                (&[], format!("{{ {} }}", x.with(|_, _| format!("{CORE}::default::Default::default()"))))
            }
            "eq" => {
                let same = |x: &Shape| {
                    let fields: Vec<String> = self
                        .order_of_equal(a, x)
                        .into_iter()
                        .map(|n| {
                            let (a, b) = (part(format!("a{n}")), part(format!("b{n}")));
                            format!("*{a} == *{b}")
                        })
                        .collect();
                    if fields.is_empty() {
                        "true".into()
                    } else {
                        fields.join(" && ")
                    }
                };
                let arms: String = shapes
                    .iter()
                    .filter(|x| !x.fields.is_empty() || shapes.len() == 1)
                    .map(|x| format!("({}, {}) => {},", x.pattern("a"), x.pattern("b"), same(x)))
                    .collect();
                let text = match shapes.len() {
                    0 => "{ match *self {} }".into(),
                    1 => format!("{{ match ({}, {}) {{ {arms} }} }}", look("self"), look("other")),
                    _ => format!(
                        "{{ {} == {} && match (self, other) {{ {arms} _ => true }} }}",
                        variant("self"),
                        variant("other")
                    ),
                };
                (&["self", "other"], text)
            }
            "cmp" | "partial_cmp" => {
                let is_partial = name == "partial_cmp";
                let by = if is_partial {
                    "PartialOrd::partial_cmp"
                } else {
                    "Ord::cmp"
                };
                let equal = if is_partial {
                    format!("{CORE}::option::Option::Some({cmp}::Ordering::Equal)")
                } else {
                    format!("{cmp}::Ordering::Equal")
                };
                let of = |x: &Shape| {
                    (0..x.fields.len()).rev().fold(equal.clone(), |rest, n| {
                        let (a, b) = (part(format!("a{n}")), part(format!("b{n}")));
                        if rest == equal {
                            format!("{cmp}::{by}({a}, {b})")
                        } else {
                            format!("match {cmp}::{by}({a}, {b}) {{ {equal} => {rest}, is => is }}")
                        }
                    })
                };
                let arms = shapes
                    .iter()
                    .map(|x| format!("({}, {}) => {},", x.pattern("a"), x.pattern("b"), of(x)));
                let arms: String = arms.collect();
                let others = if shapes.len() > 1 {
                    format!("_ => {cmp}::{by}(&{}, &{}),", variant("self"), variant("other"))
                } else {
                    String::new()
                };
                let ord = DERIVES.iter().position(|(_, of)| *of == La::ORD).expect("it is one");
                let text = if shapes.is_empty() {
                    "{ match *self {} }".into()
                } else if is_partial && a.der >> ord & 1 != 0 && !self.has_type_parameters(a) {
                    // The type has both.
                    format!("{{ {CORE}::option::Option::Some({cmp}::Ord::cmp(self, other)) }}")
                } else {
                    format!("{{ match ({}, {}) {{ {arms} {others} }} }}", look("self"), look("other"))
                };
                (&["self", "other"], text)
            }
            "hash" => {
                let hash = |what: String| format!("{CORE}::hash::Hash::hash({what}, state); ");
                let arms: String = shapes
                    .iter()
                    .map(|x| {
                        let all: String = (0..x.fields.len()).map(|n| hash(part(format!("a{n}")))).collect();
                        format!("{} => {{ {all} }}", x.pattern("a"))
                    })
                    .collect();
                let first = if shapes.len() > 1 {
                    hash(format!("&{}", variant("self")))
                } else {
                    String::new()
                };
                let text = if shapes.is_empty() {
                    "{ match *self {} }".into()
                } else {
                    format!("{{ {first} match {} {{ {arms} }} }}", look("self"))
                };
                (&["self", "state"], text)
            }
            "fmt" => {
                let formatter = format!("{CORE}::fmt::Formatter");
                let arms: String = shapes
                    .iter()
                    .map(|x| {
                        let how = match (x.fields.is_empty(), x.is_named) {
                            (true, _) => format!("{formatter}::write_str(f, {:?})", x.name),
                            (_, is_named) => {
                                let (begin, of) = if is_named {
                                    ("debug_struct", "DebugStruct")
                                } else {
                                    ("debug_tuple", "DebugTuple")
                                };
                                let of = format!("{CORE}::fmt::{of}");
                                // By their paths: a trait in scope may have methods of these names.
                                let begun = format!("&mut {formatter}::{begin}(f, {:?})", x.name);
                                let all = x.fields.iter().enumerate().fold(begun, |before, (n, name)| {
                                    let value = part(format!("a{n}"));
                                    let plain = name.strip_prefix("r#").unwrap_or(name);
                                    if is_named {
                                        format!("{of}::field({before}, {plain:?}, &{value})")
                                    } else {
                                        format!("{of}::field({before}, &{value})")
                                    }
                                });
                                format!("{of}::finish({all})")
                            }
                        };
                        format!("{} => {how},", x.pattern("a"))
                    })
                    .collect();
                let text = if shapes.is_empty() {
                    "{ match *self {} }".into()
                } else {
                    format!("{{ match {} {{ {arms} }} }}", look("self"))
                };
                (&["self", "f"], text)
            }
            other => unreachable!("nobody derives `{other}`"),
        };
        Made { params: params.iter().map(|x| x.to_string()).collect(), text, names: vec![] }
    }
}

//! The lint `deprecated` for what is named by a path or a `use`: constants, statics, types, traits, modules, variants,
//! and fns that are not called. Calls are looked at where they are compiled, see advice.rs. Only read if something asks
//! for it, see lint.rs. A single name in small letters is not looked at, as it may be a variable; nor what is given to
//! macros that may do anything with it.
use super::*;
use crate::{
    fx::advice::old_note,
    glob::{d, di, dk, mkdef, Def},
    load::X0,
};

/// The macros of the library whose arguments are expressions.
const PLAIN: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "print",
    "println",
    "eprint",
    "eprintln",
    "format",
    "write",
    "writeln",
    "panic",
    "vec",
    "dbg",
    "matches",
];

pub fn read(g: &G, items: &mut Items) -> Vec<(u32, String)> {
    let s = &mut items.0;
    let modules: HashMap<u32, u32> = (*g.root..g.modules.len() as u32)
        .map(|m| (g.modules[m as usize].tok, m))
        .collect();
    let mut found = vec![];
    for (q, module) in std::mem::take(&mut s.paths) {
        let of = if module == 0 {
            Some(*g.root)
        } else {
            s.items.get(module as usize).and_then(|x| modules.get(&x.tok).copied())
        };
        let Some(m) = of else { continue };
        let mut l = named(g, m, q);
        // `Type::name`, but not `Enum::Variant`: that is one path.
        if g.tok(q + 1) == k::PATH && g.tok(q + 2).kind() == k::IDENT {
            l.retain(|x| dk(*x) == d::TYPE && !is_variant(g, *x, g.tok(q + 2).payload()));
        }
        l.dedup();
        for x in l {
            tell(g, x, q, &mut found);
        }
    }
    for im in (0..g.imports.len()).map(|i| &g.imports[i]) {
        if !g.mine(im.tok) || im.tok >= X0 || im.module < *g.root || im.flags & crate::glob::GLOB != 0 {
            continue;
        }
        // Of two with one name nothing is known.
        if (0..g.imports.len()).any(|i| {
            let y = &g.imports[i];
            y.module == im.module && y.name == im.name && y.tok != im.tok
        }) {
            continue;
        }
        let e = g.names.get(im.module, im.name);
        for x in [e.ty, e.val] {
            tell(g, x, im.tok, &mut found);
        }
    }
    // A struct and its constructor.
    found.dedup();
    found
}

fn upper(g: &G, sym: u32) -> bool {
    match g.lit(sym).first() {
        Some(c) if c.is_ascii() => c.is_ascii_uppercase(),
        _ => g.name(sym).starts_with(char::is_uppercase),
    }
}
fn is_variant(g: &G, x: Def, name: u32) -> bool {
    let e = g.names.get(crate::glob::TYOWN | di(x) as u32, name);
    dk(e.ty) == d::VARIANT || dk(e.val) == d::VARIANT
}
/// Item `x` is named at `q`.
fn tell(g: &G, x: Def, q: u32, found: &mut Vec<(u32, String)>) {
    if x.is_none()
        || dk(x) == d::IMPORT
        || dk(x) == d::FN && matches!(g.tok(q + 1), t if t == k::PATH || t.kind() == k::LP)
    {
        return;
    }
    // A constructor is named with its struct.
    let x = if dk(x) == d::CTOR {
        let a = &g.adts[AdtId::of(x)];
        if a.ty == 0 {
            return;
        }
        mkdef(d::TYPE, a.ty)
    } else {
        x
    };
    let Some(note) = old_note(g, x, q) else { return };
    let what = match dk(x) {
        d::MOD => "module",
        d::VARIANT => match g.variants[di(x)].kind {
            Form::Named => "variant",
            Form::Tuple => "tuple variant",
            _ => "unit variant",
        },
        d::ALIAS => "type alias",
        d::FN => "function",
        d::TRAIT => "trait",
        d::CONST => {
            if !g.consts[ConstId::of(x)].kind.is_static() {
                "constant"
            } else {
                "static"
            }
        }
        _ => match g.adt(di(x) as crate::Ty).map(|a| a.kind) {
            Some(Form::Enum) => "enum",
            Some(Form::Unit) => "unit struct",
            Some(Form::Tuple) => "tuple struct",
            _ => "struct",
        },
    };
    found.push((q, format!("use of deprecated {what} `{}`{note}", g.name(g.tok(q).payload()))));
}

/// What the path that ends with the name at `q`, in module `m`, may mean: as a type and as a value.
fn named(g: &G, m: u32, q: u32) -> Vec<Def> {
    let mut a = q;
    while g.tok(a - 1) == k::PATH
        && (g.tok(a - 2).kind() == k::IDENT || [s::CRATE, s::SELF, s::SUPER].iter().any(|w| g.tok(a - 2) == kw(*w)))
    {
        a -= 2;
    }
    let first = g.tok(a);
    // `<T>::x`, `T::<U>::x`, or `::name`.
    let outside = g.tok(a - 1) == k::PATH;
    if outside && matches!(g.tok(a - 2).kind(), k::GT | k::SHR | k::IDENT | k::MACID) {
        return vec![];
    }
    if a == q {
        if outside || !upper(g, first.payload()) {
            return vec![];
        }
        return (0..2).map(|ns| g.lookup(m, first.payload(), ns)).collect();
    }
    let mut cur = if first == kw(s::CRATE) {
        mkdef(d::MOD, *g.root)
    } else if first == kw(s::SELF) {
        mkdef(d::MOD, g.real(m))
    } else if first == kw(s::SUPER) {
        g.up(mkdef(d::MOD, m))
    } else if outside {
        g.outside(m, first.payload())
    } else {
        match g.lookup(m, first.payload(), 0) {
            Def::NONE => g.outside(m, first.payload()),
            x => x,
        }
    };
    a += 2;
    while a < q && cur.is_some() {
        cur = if g.tok(a) == kw(s::SUPER) {
            g.up(cur)
        } else if dk(cur) == d::MOD {
            g.lookup(di(cur) as u32, g.tok(a).payload(), 0)
        } else {
            Def::NONE
        };
        a += 2;
    }
    let name = g.tok(q).payload();
    match dk(cur) {
        d::MOD if cur.is_some() => (0..2).map(|ns| g.lookup(di(cur) as u32, name, ns)).collect(),
        d::TYPE => {
            let e = g.names.get(crate::glob::TYOWN | di(cur) as u32, name);
            vec![if e.val.is_some() { e.val } else { e.ty }]
        }
        _ => vec![],
    }
}

impl Scan<'_> {
    /// The name at `q` ends a path, or is one. Is it to be looked at?
    pub(super) fn note_path(&mut self, q: u32) {
        let g = self.g;
        if q >= X0 || g.tok(q).kind() != k::IDENT || matches!(g.tok(q - 1), k::DOT | crate::lex::odd::DOLLAR) {
            return;
        }
        // A module on the way is not told.
        if g.tok(q + 1) == k::PATH && !upper(g, g.tok(q).payload()) {
            return;
        }
        if self.group().what == In::Macro && !self.in_plain_macro() {
            return;
        }
        let module = self.group().module;
        self.paths.push((q, module));
    }
    pub(super) fn in_plain_macro(&self) -> bool {
        let g = self.g;
        for x in self.groups.iter().rev().take_while(|x| x.what == In::Macro) {
            let a = open(g, x.end);
            if g.tok(a - 1) == k::BANG {
                return g.tok(a - 2).kind() == k::MACID && PLAIN.contains(&g.name(g.tok(a - 2).payload()));
            }
        }
        false
    }
}

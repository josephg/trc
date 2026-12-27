//! The names of types as rustc writes them in its messages: with a path where the name alone could mean another item,
//! with `'_` for lifetimes, and an `impl Trait` with its bounds. All that is only looked for once an error is certain
//! and what was wrong is read again for it (`telling`); before that a type is called by its plain name.
use crate::glob::*;
use crate::lex::k;
use crate::lex::Token;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// How exact a name is written.
#[derive(Clone, Copy, PartialEq)]
enum Style {
    Plain,
    /// With paths and lifetimes.
    Exact,
    /// With lifetimes and no paths: beside the place of an error.
    Label,
}

thread_local! {
    static STYLE: Cell<Style> = const { Cell::new(Style::Plain) };
    /// How many more types a name may be made of.
    static LEFT: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// So long may the name of a type in a label be, if it can be written with less.
const LONGEST_LABEL: usize = 40;

/// So many types a label has at most.
const MOST_IN_LABEL: usize = 50;

fn with_style<R>(style: Style, f: impl FnOnce() -> R) -> R {
    struct Back(Style);
    impl Drop for Back {
        fn drop(&mut self) {
            STYLE.set(self.0);
        }
    }
    let _back = Back(STYLE.replace(style));
    f()
}

/// `f()`, for which an error is certain.
pub fn telling<R>(f: impl FnOnce() -> R) -> R {
    with_style(Style::Exact, f)
}

/// The name that `name` makes, for a label. Of a long one parts are left out.
#[cold]
pub fn for_label(g: &G, name: impl Fn() -> String) -> String {
    if g.style() == Style::Plain {
        return name();
    }
    let limited = |limit: usize| {
        let before = LEFT.replace(limit);
        let text = crate::closures::shortened(&with_style(Style::Label, &name));
        LEFT.set(before);
        text
    };
    let whole = limited(usize::MAX);
    if whole.chars().count() <= LONGEST_LABEL {
        return whole;
    }
    let shorter = (0..=MOST_IN_LABEL).rev().map(limited);
    shorter
        .into_iter()
        .find(|text| text.chars().count() <= LONGEST_LABEL)
        .unwrap_or("...".into())
}

/// Is there still room for a type in a label? It is taken.
pub fn has_room() -> bool {
    let left = LEFT.get();
    if left != usize::MAX {
        LEFT.set(left.saturating_sub(1));
    }
    left != 0
}

/// Which names mean more than one item, and the paths of items that have been asked for.
pub type Ambiguous = HashSet<(Kind, u32)>;

/// Names of types and of values do not meet.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Kind {
    Type,
    Value,
}

impl G {
    fn style(&self) -> Style {
        match STYLE.get() {
            Style::Plain if self.lenient.on => Style::Exact,
            style => style,
        }
    }
    /// The name of a struct, enum or union with these arguments.
    pub fn name_of_adt(&self, adt: u32, args: &[String]) -> String {
        let adt = &self.adts[adt as usize];
        let style = self.style();
        let name = if style == Style::Exact {
            self.trimmed_path(mkdef(d::TYPE, adt.ty))
        } else {
            self.name(adt.name).to_string()
        };
        let lifetimes = if style == Style::Plain {
            0
        } else {
            self.lifes_of(adt.lt).len()
        };
        let args: Vec<&str> = std::iter::repeat_n("'_", lifetimes)
            .chain(args.iter().map(|arg| &arg[..]))
            .collect();
        if args.is_empty() {
            name
        } else {
            format!("{name}<{}>", args.join(", "))
        }
    }
    /// The name of a type or trait, with its path if there is another item of that name.
    pub fn trimmed_path(&self, def: Def) -> String {
        let (name, module, tok) = match dk(def) {
            d::TRAIT => {
                let of = &self.traits[TraitId::at(di(def) as u32)];
                (of.name, of.module, of.tok)
            }
            _ => {
                let Some(of) = self.adt(di(def) as Ty) else {
                    return self.tyname(di(def) as Ty);
                };
                (of.name, of.module, of.tok)
            }
        };
        let plain = self.name(name).to_string();
        if self.style() != Style::Exact || !self.is_ambiguous(Kind::Type, name) {
            return plain;
        }
        if self.own(tok) {
            let mut path = plain;
            let mut around = module;
            while around != *self.root && around != 0 {
                let of = &self.modules[around as usize];
                if !of.block {
                    path = format!("{}::{path}", self.name(of.name));
                }
                around = of.parent;
            }
            return path;
        }
        crate::importable::visible_path(self, def, name).unwrap_or(plain)
    }
    /// `Tr<u8>`, with the arguments that `args` has behind `Self`.
    pub fn name_of_trait(&self, tr: TraitId, args: &Ty) -> String {
        let name = self.trimmed_path(mkdef(d::TRAIT, tr.bits()));
        if self.style() == Style::Plain {
            return name;
        }
        let all = self.trargs(tr, args);
        with_list(
            name,
            self.written_args(tr, all[0], &all[1..])
                .iter()
                .map(|arg| self.tyname(*arg))
                .collect(),
        )
    }
    /// `fn(u8) -> T {path::<T>}`: the path of fn `f`, whose own type arguments and those of its impl have the names
    /// `args`. `named` names a type of its head.
    pub fn path_of_fn(&self, f: &Func, args: &[String], named: &dyn Fn(Ty) -> String) -> String {
        let name = self.name(f.name);
        let turbofish = |name: &str, args: &[String]| {
            if args.is_empty() {
                name.to_string()
            } else {
                format!("{name}::<{}>", args.join(", "))
            }
        };
        let own = args.get(f.nig as usize..).unwrap_or(&[]);
        if self.style() == Style::Plain {
            let owner = if f.has_no_type() {
                String::new()
            } else {
                named(f.self_ty) + "::"
            };
            return owner + &turbofish(name, own);
        }
        if f.derived() && f.import == 2 {
            let adt = match dk(f.constructs()) {
                d::VARIANT => self.variants[di(f.constructs())].adt,
                _ => di(f.constructs()) as u32,
            };
            let owner = turbofish(&self.trimmed_path(mkdef(d::TYPE, self.adts[adt as usize].ty)), args);
            return if dk(f.constructs()) == d::VARIANT {
                format!("{owner}::{name}")
            } else {
                owner
            };
        }
        let tr = match f.home.get() {
            Home::Own => None,
            Home::Impl(im) => {
                let of = &self.timpls[im as usize];
                Some((of.tr, self.trargs(of.tr, &of.args).iter().map(|arg| named(*arg)).collect::<Vec<_>>()))
            }
            Home::Trait(tr) => {
                let count = (self.traits[tr].np as usize).min(args.len());
                Some((tr, args[..count].to_vec()))
            }
        };
        if let Some((tr, of)) = tr {
            let path = with_list(self.trimmed_path(mkdef(d::TRAIT, tr.bits())), of.get(1..).unwrap_or(&[]).to_vec());
            let me = of.first().map_or("_", |me| &me[..]);
            return format!("<{me} as {path}>::{}", turbofish(name, own));
        }
        if f.has_no_type() {
            let path = self.trimmed_fn(f);
            return turbofish(&path, own);
        }
        let owner = named(f.self_ty);
        let is_adt = mods(f.self_ty) == 0 && self.adt(f.self_ty).is_some();
        let owner = if is_adt {
            owner.replacen('<', "::<", 1)
        } else {
            format!("{}::<impl {owner}>", self.path_of(f.module))
        };
        format!("{owner}::{}", turbofish(name, own))
    }
    /// The path of a fn that is in no impl or trait.
    fn trimmed_fn(&self, f: &Func) -> String {
        let name = self.name(f.name).to_string();
        if self.own(f.sig) || !self.is_ambiguous(Kind::Value, f.name) {
            return name;
        }
        crate::importable::visible_fn(self, f).unwrap_or(name)
    }
    /// Does this name mean more than one item?
    fn is_ambiguous(&self, kind: Kind, name: u32) -> bool {
        self.lenient.ambiguous.get_or_init(|| ambiguous(self)).contains(&(kind, name))
    }
    /// How the fn `f` of the library is named where one of its bounds is told of: as exactly as needed, and in short.
    /// `me`: the type that it belongs to, as it is written in the head of the impl.
    pub fn names_of_library_fn(&self, f: &Func, me: &str) -> (String, String) {
        let name = self.name(f.name);
        // `def`, by its path if the name alone would not do.
        let exact = |def: Def, name: u32| {
            let path = self
                .is_ambiguous(Kind::Type, name)
                .then(|| crate::importable::visible_path(self, def, name));
            path.flatten().unwrap_or_else(|| self.name(name).into())
        };
        if let Some(tr) = f.home.as_trait() {
            let of = self.traits[tr].name;
            let path = if self.is_ambiguous(Kind::Value, f.name) {
                // Also a trait whose name is the only one has its path then.
                let path = crate::importable::visible_path(self, mkdef(d::TRAIT, tr.bits()), of);
                format!("{}::{name}", path.unwrap_or_else(|| self.name(of).into()))
            } else {
                name.into()
            };
            return (path, format!("{}::{name}", self.name(of)));
        }
        if f.has_no_type() {
            return (self.trimmed_fn(f), name.into());
        }
        let short = format!("{me}::{name}");
        let Some(adt) = self.adt(f.self_ty).filter(|_| mods(f.self_ty) == 0) else {
            let module = &self.modules[f.module as usize];
            let path = crate::importable::visible_path(self, mkdef(d::MOD, f.module), module.name);
            // One that only core shows is named by all of its path.
            let is_shown = path.is_some_and(|path| !path.starts_with("core::"));
            let module = if is_shown {
                self.name(module.name).to_string()
            } else {
                self.path_of(f.module)
            };
            let path = format!("{module}::<impl {me}>::{name}");
            return (path.clone(), path);
        };
        (exact(mkdef(d::TYPE, adt.ty), adt.name) + short.strip_prefix(self.name(adt.name)).unwrap_or(&short), short)
    }
    /// The names for the lifetimes of a fn that nobody named, `for<'a> `, and its parameters and result with these.
    pub fn signature(
        &self,
        params: Vec<String>,
        more: &str,
        result: Option<String>,
        is_method: bool,
    ) -> (String, String) {
        if self.style() == Style::Plain {
            let result = result.map_or(String::new(), |result| format!(" -> {result}"));
            return (String::new(), format!("fn({}{more}){result}", params.join(", ")));
        }
        let mut names = Lifetimes(0);
        let mut of_first = 0;
        let mut named = vec![];
        for param in &params {
            named.push(names.with(param, None));
            if named.len() == 1 {
                of_first = names.0;
            }
        }
        // What the result borrows from: the receiver, or the only parameter with a lifetime.
        let source = (is_method && of_first > 0 || names.0 == 1).then_some(0);
        let result = match (result, source) {
            (None, _) => String::new(),
            (Some(result), None) => format!(" -> {result}"),
            (Some(result), source) => format!(" -> {}", names.with(&result, source)),
        };
        let signature = format!("fn({}{more}){result}", named.join(", "));
        if names.0 == 0 {
            return (String::new(), signature);
        }
        let all: Vec<String> = (0..names.0).map(lifetime).collect();
        (format!("for<{}> ", all.join(", ")), signature)
    }
    /// Is there a `?Sized` among the bounds of the `impl` at `at`?
    pub fn is_relaxed_opaque(&self, at: u32) -> bool {
        // An `async fn` has no `impl`.
        if self.tok(at) != crate::lex::kw(crate::lex::s::IMPL) {
            return false;
        }
        let Ok(end) = guard(|| self.skip_ty(at)) else {
            return false;
        };
        let mut q = at + 1;
        while q < end && !self.relaxing(q) {
            q = match self.tok(q).kind() {
                k::LT => self.skip_angles(q),
                k::LP | k::LB => q + self.tok(q).payload() + 1,
                _ => q + 1,
            };
        }
        q < end
    }
    /// May the opaque type `it` have no size? It is an `impl Trait + ?Sized`, and nothing else in there asks for one:
    /// not `Sized`, nor a trait like `Clone`.
    pub fn may_lack_opaque(&self, it: u32) -> bool {
        let item = &self.atys[it as usize];
        self.is_relaxed_opaque(item.tok) && {
            let bounds = self.bounds.slice(item.b0 as usize, item.nb as usize);
            let asks = |bound: &Bound| bound.tr.is_trait() && self.self_sized(bound.tr.expect_trait());
            !bounds.iter().any(asks) && !self.says_sized(item.tok)
        }
    }
    /// Is there a `Sized` without a `?` among the bounds of the `impl` at `at`? It is not kept as one.
    fn says_sized(&self, at: u32) -> bool {
        let sized = crate::lex::tok(k::IDENT, crate::lex::s::SIZED);
        let end = guard(|| self.skip_ty(at)).unwrap_or(at);
        let mut q = at + 1;
        while q < end {
            if self.tok(q) == sized && !self.relaxing(crate::spans::path_start(self, q) - 1) {
                return true;
            }
            q = match self.tok(q).kind() {
                k::LT => self.skip_angles(q),
                k::LP | k::LB => q + self.tok(q).payload() + 1,
                _ => q + 1,
            };
        }
        false
    }
    /// `impl Iterator<Item = u8> + Clone`: the opaque type `item` with the arguments `args` of its fn.
    pub fn name_of_opaque(&self, item: u32, args: Ty) -> String {
        if self.style() == Style::Plain {
            return "impl Trait".into();
        }
        let item = &self.atys[item as usize];
        let args = self.tuple_of(args).to_vec();
        let mut names: Vec<(TraitId, String, Vec<String>)> = vec![];
        let bounds = self.bounds.slice(item.b0 as usize, item.nb as usize);
        for bound in bounds.iter().filter(|bound| bound.tr.is_trait()) {
            let all = self.trargs(bound.tr.expect_trait(), &bound.args);
            let written = self.written_args(bound.tr.expect_trait(), all[0], &all[1..]);
            let written = written.iter().map(|arg| self.tyname(self.subst(*arg, &args))).collect();
            names.push((bound.tr.expect_trait(), self.trimmed_path(mkdef(d::TRAIT, bound.tr.bits())), written));
        }
        for bound in bounds.iter().filter(|bound| bound.tr.as_item().is_some()) {
            let of = &self.atys[bound.tr.expect_item() as usize];
            let value = self.tyname(self.subst(self.pair(bound.args).1, &args));
            if let Some(name) = names.iter_mut().find(|name| of.of.is_trait(name.0)) {
                name.2.push(format!("{} = {value}", self.name(of.name)));
            }
        }
        let one = |(tr, name, args): &(TraitId, String, Vec<String>)| match &args[..] {
            [] => name.clone(),
            [of, result @ ..] if matches!(*tr, FN | FNMUT | FNONCE) && of.starts_with('(') => {
                let of = of.strip_suffix(",)").map_or(of.clone(), |of| format!("{of})"));
                let result = result
                    .first()
                    .and_then(|result| result.split_once(" = "))
                    .map(|result| result.1);
                let result = result.filter(|result| *result != "()").map(|result| format!(" -> {result}"));
                format!("{name}{of}{}", result.unwrap_or_default())
            }
            args => format!("{name}<{}>", args.join(", ")),
        };
        let mut names: Vec<String> = names.iter().map(one).collect();
        let is_sized = |bound: &Bound| bound.tr == self.lang_tr(La::TSIZED);
        if self.is_relaxed_opaque(item.tok) && !bounds.iter().any(is_sized) {
            names.push("?Sized".into());
        }
        if names.is_empty() {
            "impl Sized".into()
        } else {
            format!("impl {}", names.join(" + "))
        }
    }
}

fn with_list(name: String, args: Vec<String>) -> String {
    if args.is_empty() {
        name
    } else {
        format!("{name}<{}>", args.join(", "))
    }
}

/// How many lifetimes without a name there have been.
struct Lifetimes(usize);

fn lifetime(number: usize) -> String {
    format!("'{}", (b'a' + (number % 26) as u8) as char)
}

impl Lifetimes {
    /// `text`, the name of a type, with names for the lifetimes that have none: `only`, or a new one for each.
    fn with(&mut self, text: &str, only: Option<usize>) -> String {
        // A fn or closure within it has lifetimes of its own.
        if text.contains("n(") || text.contains("{") || self.0 >= 26 {
            return text.into();
        }
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find(['&', '\'']) {
            out += &rest[..at];
            rest = &rest[at..];
            let of_reference = rest.starts_with('&');
            if !of_reference && !rest.starts_with("'_") {
                out.push('\'');
                rest = &rest[1..];
                continue;
            }
            let number = only.unwrap_or(self.0);
            if only.is_none() {
                self.0 += 1;
            }
            if of_reference {
                out += &format!("&{} ", lifetime(number));
                rest = &rest[1..];
            } else {
                out += &lifetime(number);
                rest = &rest[2..];
            }
        }
        out + rest
    }
}

/// The names of types, traits and modules that mean more than one item, here or in the crates that this one can name.
#[cold]
fn ambiguous(g: &G) -> Ambiguous {
    let mut first: HashMap<(Kind, u32), Def> = HashMap::new();
    let mut several = HashSet::new();
    let mut add = |kind: Kind, name: u32, def: Def| {
        if *first.entry((kind, name)).or_insert(def) != def {
            several.insert((kind, name));
        }
    };
    for adt in (g.base.adts as usize..g.adts.len())
        .map(|i| &g.adts[i])
        .filter(|adt| adt.tok != 0)
    {
        add(Kind::Type, adt.name, mkdef(d::TYPE, adt.ty));
    }
    for i in g.base.aliases as usize..g.aliases.len() {
        let alias = &g.aliases[i];
        if g.tok(alias.tok - 1).kind() == k::IDENT {
            add(Kind::Type, g.tok(alias.tok - 1).payload(), mkdef(d::ALIAS, i as u32));
        }
    }
    for i in g.own_traits() {
        add(Kind::Type, g.traits[i].name, mkdef(d::TRAIT, i.bits()));
    }
    for i in (*g.root as usize..g.modules.len()).filter(|i| !g.modules[*i].block) {
        add(Kind::Type, g.modules[i].name, mkdef(d::MOD, i as u32));
    }
    for i in (g.base.fns as usize..g.fns.len()).filter(|i| g.fns[*i].self_ty == NONE && g.fns[*i].home.is_own()) {
        add(Kind::Value, g.fns[i].name, mkdef(d::FN, i as u32));
    }
    crate::importable::each_foreign_name(g, &mut add);
    several
}

//! What asks that a type implements a trait: the bound of the fn that is called with it, of the type or trait that it
//! is an argument of, or of the associated type that it is given as. rustc shows that bound below the error. It is
//! found again by the names around the place. Only for errors, and in doubt nothing is said.
use crate::around::{around_argument, own_fns, Reasons, Value};
use crate::attr;
use crate::fail::{unless_wrong, Applicability, Edit, Labelled, Remark};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, odd, s};
use crate::marks::Extent;
use crate::spans;

/// What asks at `at` for trait `tr`, which the type called `name` has not.
#[cold]
pub fn reasons(g: &G, at: u32, tr: TraitId, name: &str) -> Reasons {
    unless_wrong(|| required(g, at, Asked { tr, item: None }, name)).unwrap_or_default()
}

/// What says at `at` which type the associated type `item` has to be.
#[cold]
pub fn reasons_of_type(g: &G, at: u32, item: ATyId) -> Reasons {
    let name = Some(g.atys[item].name);
    let of = |tr| unless_wrong(|| required(g, at, Asked { tr, item: name }, "")).unwrap_or_default();
    let tr = g.trait_of(item);
    if tr != FNONCE {
        return of(tr);
    }
    // `Fn` and `FnMut` have the result of `FnOnce`.
    let all = [FNONCE, FNMUT, FN].map(of);
    all.into_iter().max_by_key(|reasons| reasons.remarks.len()).unwrap_or_default()
}

/// What a bound says: `tr`, or of `tr<item = ..>` what is within.
#[derive(Clone, Copy)]
struct Asked {
    tr: TraitId,
    item: Option<u32>,
}

fn required(g: &G, at: u32, asked: Asked, name: &str) -> Reasons {
    let tr = asked.tr;
    for user in users(g, at) {
        let mut items = items_named(g, g.original(user.name).payload());
        items.extend(user.item);
        let is_known = !items.is_empty();
        let mut found = items.iter().filter_map(|item| Some((item, item.bound(g, asked, &user.which)?)));
        let first = found.next();
        let is_only = found.next().is_none();
        let call = Labelled {
            tok: user.start,
            extent: if user.start == user.name {
                Extent::Token
            } else {
                Extent::Path
            },
            label: "required by a bound introduced by this call".into(),
        };
        let of_call = matches!(user.which, Which::Argument(_));
        let marked = user.open.map_or(vec![], |open| spans::arguments_with_bound(g, open, tr));
        let unsatisfied = |tok: &u32| Labelled {
            tok: *tok,
            extent: Extent::Expr,
            label: format!("`{name}` doesn't satisfy the trait bound"),
        };
        match first.filter(|_| is_only) {
            Some((item, bound)) => {
                return Reasons {
                    beside: if of_call {
                        vec![call]
                    } else {
                        marked.iter().map(unsatisfied).collect()
                    },
                    remarks: std::iter::once(item.remark(g, &bound))
                        .chain(item.relaxing(g, &bound))
                        .collect(),
                    extent: None,
                }
            }
            // The fn of the trait itself.
            None if of_call
                && crate::around::called_fn(g, spans::bracket_behind_path(g, user.start))
                    .is_some_and(|f| f.home.as_trait() == Some(tr)) =>
            {
                return Reasons { beside: vec![call], ..Reasons::default() }
            }
            // A fn of a library.
            None if of_call && !is_known && tr != g.lang_tr(La::TSIZED) => {
                return Reasons { beside: vec![call], ..Reasons::default() }
            }
            None => {}
        }
    }
    Reasons::default()
}

/// The bound with trait `tr` of what is named at `name`, if that is one item of this program.
#[cold]
pub fn bound_of(g: &G, name: u32, tr: TraitId) -> Option<Remark> {
    let find = || {
        let items = items_named(g, g.tok(name).payload());
        let [item] = &items[..] else { return None };
        Some(item.remark(g, &item.bound(g, Asked { tr, item: None }, &Which::Any)?))
    };
    unless_wrong(find).flatten()
}

/// The name of `tr` in the `#[derive(..)]` of the struct or enum in whose fields `at` is: what that makes asks for it.
#[cold]
pub fn deriving(g: &G, at: u32, tr: TraitId) -> Option<Labelled> {
    // The name of the field stands before its type.
    let name = |ty: u32| if g.tok(ty - 1) == k::COLON { ty - 2 } else { ty };
    let holds = |adt: &&Adt| {
        let fields = crate::sizeless::written_fields(g, adt);
        fields
            .iter()
            .any(|field| matches!(field.extent, Extent::UpTo(end) if (name(field.tok)..end).contains(&at)))
    };
    let adt = g.own_adts().map(|i| &g.adts[i]).filter(|adt| g.own(adt.tok)).find(holds)?;
    let name = attr::name_at(g, adt);
    let call = attr::derive_at(g, name, g.traits[tr].name);
    let label = "in this derive macro expansion".into();
    (call != name).then_some(Labelled { tok: call, extent: Extent::Token, label })
}

/// Which type of an item it is that has to implement the trait.
enum Which {
    /// That of an argument of a fn, `self` not counted.
    Argument(usize),
    /// A generic argument, lifetimes not counted.
    Generic(usize),
    /// Nothing tells it.
    Any,
}

/// The use of an item, whose bounds are to be kept.
struct User {
    /// The token of its name there, and the first one of its path.
    name: u32,
    start: u32,
    which: Which,
    /// The item, if it is found otherwise than by its name.
    item: Option<Item>,
    /// The `(` of the call, if it is one and its name or path is at fault.
    open: Option<u32>,
}

/// What the type or value at `at` is used for, the most likely first.
fn users(g: &G, at: u32) -> Vec<User> {
    let mut users = vec![];
    if let Some(open) = unless_wrong(|| around_argument(g, &Value::around(g, at))).flatten() {
        let mut name = open - 1;
        if matches!(g.tok(name), k::GT | k::SHR) {
            name = spans::open_angle(g, name) - 2;
        }
        if g.tok(name).kind() == k::IDENT {
            let which = Which::Argument(spans::list(g, open + 1, at + 1).len().max(1) - 1);
            let is_method = g.tok(name - 1) == k::DOT;
            let start = if is_method { name } else { spans::path_start(g, name) };
            users.push(User { name, start, which, item: Item::called_at(g, open), open: None });
        }
    }
    users.extend(around_generic(g, at));
    // A wrong type in a declaration is replaced once it is known.
    if g.original(at).kind() == k::IDENT {
        let mut name = at;
        while g.tok(name + 1) == k::PATH && g.tok(name + 2).kind() == k::IDENT {
            name += 2;
        }
        let open = spans::bracket_behind_path(g, at);
        users.push(User {
            name,
            start: at,
            which: Which::Any,
            item: Item::called_at(g, open),
            open: Some(open),
        });
    }
    users.extend(given_type(g, at));
    if g.tok(at - 1) == kw(s::FOR) && g.tok(at - 2).kind() != k::LC {
        // `impl Trait for ..`
        let mut name = at - 2;
        if matches!(g.tok(name), k::GT | k::SHR) {
            name = spans::open_angle(g, name) - 1;
        }
        users.push(User { name, start: name, which: Which::Any, item: None, open: None });
    }
    users
}

/// What the type at `at` is a generic argument of.
fn around_generic(g: &G, at: u32) -> Option<User> {
    if !matches!(g.tok(at - 1), k::LT | k::COMMA) {
        return None;
    }
    let mut open = at - 1;
    while g.tok(open) != k::LT {
        open = match g.tok(open).kind() {
            k::RP | k::RB | k::RC => attr::open_of(g, open) - 1,
            k::GT | k::SHR => spans::open_angle(g, open) - 1,
            k::LP | k::LB | k::LC | k::SEMI | k::EOF => return None,
            _ => open - 1,
        };
    }
    let name = if g.tok(open - 1) == k::PATH { open - 2 } else { open - 1 };
    if g.tok(name).kind() != k::IDENT {
        return None;
    }
    let before = spans::list(g, open + 1, at);
    let number = before.iter().filter(|q| g.tok(**q).kind() != k::LIFE && **q != at).count();
    Some(User {
        name,
        start: spans::path_start(g, name),
        which: Which::Generic(number),
        item: None,
        open: None,
    })
}

/// The associated type of a trait that is given as the type at `at`: `type Name = ..;`.
fn given_type(g: &G, at: u32) -> Option<User> {
    if g.tok(at - 1) != k::EQ {
        return None;
    }
    let mut name = at - 2;
    while g.tok(name - 1) != kw(s::TYPE) {
        name = match g.tok(name).kind() {
            k::SEMI | k::LC | k::RC | k::EOF => return None,
            _ => name - 1,
        };
    }
    let block = crate::around::opener(g, name);
    let words = spans::head_words(g, block);
    let start = block - words.len() as u32;
    let symbol = if g.tok(start).kind() == k::KW && words.contains(&kw(s::TRAIT)) {
        let back = words.iter().position(|word| *word == kw(s::TRAIT))? as u32;
        g.tok(block - back).payload()
    } else {
        // Behind the path of the trait comes `for`.
        let back = words.iter().position(|word| *word == kw(s::FOR))? as u32;
        let mut last = block - 1 - back - 1;
        if matches!(g.tok(last), k::GT | k::SHR) {
            last = spans::open_angle(g, last) - 1;
        }
        g.tok(last).payload()
    };
    let of = own_traits(g).find(|t| g.traits[*t].name == symbol)?;
    let list = &g.traits[of];
    let symbol = g.tok(name).payload();
    let types = list.t0.run(list.nt).map(|i| &g.atys[i]);
    let ty = types.into_iter().find(|ty| ty.name == symbol && ty.tok != 0)?;
    let of_trait = Item::of_trait(g, list);
    let item = Item {
        name: ty.tok - 1,
        path: format!("{}::{}", of_trait.path, g.name(symbol)),
        short: format!("{}::{}", of_trait.short, g.name(symbol)),
        owner: Some(of_trait.name),
        params: None,
    };
    Some(User { name, start: name, which: Which::Any, item: Some(item), open: None })
}

fn own_traits(g: &G) -> impl Iterator<Item = TraitId> + '_ {
    g.own_traits().filter(|i| g.traits[*i].tok != 0)
}

/// Something with bounds.
struct Item {
    /// The token of its name where it is declared.
    name: u32,
    /// How rustc names it, with its module and without.
    path: String,
    short: String,
    /// `impl`, or the name of a trait, of which it is a part.
    owner: Option<u32>,
    /// The `(` of the parameters of a fn.
    params: Option<u32>,
}

/// A bound, or the parameter that must be `Sized` as nothing else is said.
struct Asking {
    tok: u32,
    is_implicit: bool,
    /// `Item = Type` of the bound, if that is what is asked for, or the type behind `->`.
    item: Option<std::ops::Range<u32>>,
}

/// All of this crate that have this name and could have bounds.
fn items_named(g: &G, symbol: u32) -> Vec<Item> {
    let mut items: Vec<Item> = own_fns(g)
        .filter(|f| f.name == symbol && f.sig != 0 && !f.home.is_impl())
        .filter_map(|f| Item::of_fn(g, f))
        .collect();
    let has_name = |adt: &&Adt| {
        let variants = g.variants.slice(adt.variants as usize, adt.nvariants as usize);
        adt.name == symbol || variants.iter().any(|variant| variant.name == symbol)
    };
    let adts = g.own_adts().map(|i| &g.adts[i]);
    items.extend(adts.filter(|adt| adt.tok != 0).filter(has_name).map(|adt| {
        let (path, short) = names(g, adt.module, adt.tok, adt.name);
        let mut name = adt.tok - 1;
        while ![s::STRUCT, s::ENUM, s::UNION].contains(&g.tok(name - 1).payload()) {
            name -= 1;
        }
        Item { name, path, short, owner: None, params: None }
    }));
    let traits = own_traits(g).map(|i| &g.traits[i]);
    items.extend(traits.filter(|t| t.name == symbol).map(|t| Item::of_trait(g, t)));
    items
}

/// How rustc names an item: by its path from the root of the crate if there is another one with its name, and without.
fn names(g: &G, module: u32, tok: u32, name: u32) -> (String, String) {
    let short: String = g.name(name).into();
    let fns = own_fns(g)
        .filter(|f| f.name == name && f.has_no_type() && f.home.is_own())
        .count();
    let adts = g.own_adts().filter(|i| g.adts[*i].name == name).count();
    let traits = own_traits(g).filter(|i| g.traits[*i].name == name).count();
    if fns + adts + traits <= 1 {
        return (short.clone(), short);
    }
    let path = g.item_path(module, tok, name);
    (path.split_once("::").map_or(path.clone(), |x| x.1.into()), short)
}

impl Item {
    /// The fn of the library that is called at `open`.
    fn called_at(g: &G, open: u32) -> Option<Item> {
        let crate::around::Called::Item(def) = *g.lenient.called.lock().unwrap().get(&open)? else {
            return None;
        };
        let f = (dk(def) == d::FN).then(|| &g.fns[FnId::of(def)])?;
        if FnId::of(def) >= g.base.fns || g.srcpos(f.sig) != f.sig {
            return None;
        }
        Item::of_fn(g, f)
    }
    fn of_trait(g: &G, t: &Trait) -> Item {
        let mut name = t.tok - 1;
        while g.tok(name - 1) != kw(s::TRAIT) {
            name -= 1;
        }
        let (path, short) = names(g, t.module, t.tok, t.name);
        Item { name, path, short, owner: None, params: None }
    }
    fn of_fn(g: &G, f: &Func) -> Option<Item> {
        let name = crate::around::name_of(g, f)?;
        let own = g.name(f.name);
        if !g.own(f.sig) {
            return Item::of_library_fn(g, f, name);
        }
        if !f.home.is_own() {
            let of = Item::of_trait(g, &g.traits[f.home.expect_trait()]);
            let (path, short) = (format!("{}::{own}", of.path), format!("{}::{own}", of.short));
            return Some(Item { name, path, short, owner: Some(of.name), params: Some(f.sig) });
        }
        if f.has_no_type() {
            let (path, short) = names(g, f.module, name, f.name);
            return Some(Item { name, path, short, owner: None, params: Some(f.sig) });
        }
        let mut head = crate::around::opener(g, name);
        while g.tok(head) != kw(s::IMPL) {
            head -= 1;
        }
        let mut ty = head + 1;
        if g.tok(ty) == k::LT {
            ty = g.skip_angles(ty);
        }
        let module = match g.adt(f.self_ty).filter(|adt| adt.tok != 0) {
            Some(adt) => {
                let path = names(g, adt.module, adt.tok, adt.name).0;
                path.rsplit_once("::").map_or(String::new(), |x| format!("{}::", x.0))
            }
            None => String::new(),
        };
        let short = format!("{}::{own}", as_value(g, ty, g.skip_ty(ty)));
        Some(Item { name, path: module + &short, short, owner: Some(head), params: Some(f.sig) })
    }
    fn of_library_fn(g: &G, f: &Func, name: u32) -> Option<Item> {
        let mut head = crate::around::opener(g, name);
        let is_free = f.has_no_type() && f.home.is_own();
        while !is_free && ![kw(s::IMPL), kw(s::TRAIT)].contains(&g.tok(head)) {
            head = head.checked_sub(1)?;
        }
        let mut ty = head + 1;
        if g.tok(ty) == k::LT {
            ty = g.skip_angles(ty);
        }
        let me = if f.has_no_type() {
            String::new()
        } else {
            as_value(g, ty, g.skip_ty(ty))
        };
        let (path, short) = g.names_of_library_fn(f, &me);
        // Its bounds stand behind `impl`, or behind the name of a trait.
        let owner = (!is_free).then(|| if f.has_no_type() { head + 1 } else { head });
        Some(Item { name, path, short, owner, params: Some(f.sig) })
    }
    /// The only bound with trait `tr` that can be meant.
    fn bound(&self, g: &G, asked: Asked, which: &Which) -> Option<Asking> {
        let tr = asked.tr;
        let symbol = g.traits[tr].name;
        let mut bounds = bounds_of(g, self.name, symbol);
        if let Some(owner) = self.owner {
            bounds.extend(bounds_of(g, owner, symbol));
        }
        let params = type_params(g, self.name);
        let is_meant = |param: u32| match which {
            Which::Any => true,
            Which::Generic(i) => params.get(*i).is_none_or(|q| g.tok(*q).payload() == param),
            Which::Argument(i) => self.is_type_of(g, *i, param),
        };
        if bounds.len() > 1 {
            bounds.retain(|q| bounded_name(g, *q).is_some_and(|name| is_meant(name)));
        }
        match bounds[..] {
            [tok] => {
                let item = match asked.item {
                    None => None,
                    Some(name) => Some(item_in_bound(g, tok, name)?),
                };
                return Some(Asking { tok, is_implicit: false, item });
            }
            _ if asked.item.is_some() => return None,
            [] if tr == g.lang_tr(La::TSIZED) => {}
            _ => return None,
        }
        let is_open = |q: &u32| g.tok(*q + 1) == k::COLON && g.tok(*q + 2) == odd::QUEST;
        let mut meant = params.iter().filter(|q| is_meant(g.tok(**q).payload()) && !is_open(q));
        let tok = *meant.next()?;
        meant.next().is_none().then_some(Asking { tok, is_implicit: true, item: None })
    }
    /// Does the type parameter `param` occur in the type of the argument with this number?
    fn is_type_of(&self, g: &G, number: usize, param: u32) -> bool {
        let Some(open) = self.params else {
            return true;
        };
        let end = open + g.tok(open).payload();
        let mut list = spans::list(g, open + 1, end);
        let is_self = |q: u32| (q..end).take(4).any(|q| g.tok(q) == kw(s::SELF));
        if list.first().is_some_and(|q| is_self(*q)) {
            list.remove(0);
        }
        let Some(from) = list.get(number) else {
            return true;
        };
        let to = list.get(number + 1).copied().unwrap_or(end);
        (*from..to).any(|q| g.tok(q).kind() == k::IDENT && g.tok(q).payload() == param)
    }
    /// The proposal to ask for no size, of a fn of this program.
    fn relaxing(&self, g: &G, bound: &Asking) -> Option<Remark> {
        if !bound.is_implicit || !g.own(self.name) || self.params.is_none() {
            return None;
        }
        let mut last = bound.tok;
        let has_bounds = g.tok(last + 1) == k::COLON;
        while !matches!(g.tok(last + 1), k::COMMA | k::GT | k::SHR | k::EQ | k::EOF) {
            last = if g.tok(last + 1) == k::LT {
                g.skip_angles(last + 1) - 1
            } else {
                g.behind_tree(last + 1) - 1
            };
        }
        let with = if has_bounds { " + ?Sized" } else { ": ?Sized" };
        Some(Remark {
            level: "help",
            text: "consider relaxing the implicit `Sized` restriction".into(),
            ways: vec![vec![Edit::behind(last, with)]],
            applicability: Applicability::MachineApplicable,
            ..Remark::default()
        })
    }
    /// `note: required by a bound in ..`
    fn remark(&self, g: &G, bound: &Asking) -> Remark {
        let (kind, what) = if bound.is_implicit {
            ("an implicit `Sized` bound", "the implicit `Sized` requirement on this type parameter")
        } else {
            ("a bound", "this bound")
        };
        let tok = bound.item.as_ref().map_or(bound.tok, |item| item.start);
        let extent = match g.tok(bound.tok).kind() {
            _ if let Some(item) = &bound.item => Extent::UpTo(item.end),
            _ if bound.is_implicit => Extent::Token,
            // `[const] Trait`
            k::LB => Extent::UpTo(g.skip_ty(g.behind_tree(bound.tok))),
            _ => Extent::Type,
        };
        let line = |tok: u32| Labelled { tok, extent: Extent::Line, label: String::new() };
        let mut places = vec![Labelled { tok, extent, label: format!("required by {what} in `{}`", self.short) }];
        places.extend(self.owner.map(|owner| line(attr::head_of(g, owner))));
        places.push(line(self.name));
        Remark {
            level: "note",
            text: format!("required by {kind} in `{}`", self.path),
            places,
            ..Remark::default()
        }
    }
}

/// The type between these tokens as it is written before `::`: `A::<B, C>`.
fn as_value(g: &G, from: u32, to: u32) -> String {
    let text = as_written(g, from, to);
    if text.starts_with('<') {
        text
    } else {
        text.replacen('<', "::<", 1)
    }
}

/// The type between these tokens.
pub fn as_written(g: &G, from: u32, to: u32) -> String {
    let mut text = String::new();
    for q in from..to {
        text.push_str(&g.tok_text(g.tok(q)));
        if g.tok(q) == k::COMMA || g.tok(q).kind() == k::KW || g.tok(q).kind() == k::LIFE && g.tok(q - 1) == k::AND {
            text.push(' ');
        }
    }
    text
}

/// The names of the type parameters in the list behind `name`.
fn type_params(g: &G, name: u32) -> Vec<u32> {
    if g.tok(name + 1) != k::LT {
        return vec![];
    }
    let mut params = spans::list(g, name + 2, g.skip_angles(name + 1) - 1);
    params.retain(|q| g.tok(*q).kind() == k::IDENT);
    params
}

/// The bounds with a trait of this name of the item with its name, or `impl`, at `name`.
pub fn bounds_of(g: &G, name: u32, symbol: u32) -> Vec<u32> {
    let mut bounds = vec![];
    let mut find = |from: u32, to: u32, signs: &[u32]| {
        for q in from..to {
            if g.tok(q).kind() != k::IDENT || g.tok(q).payload() != symbol {
                continue;
            }
            let mut start = spans::path_start(g, q);
            if g.tok(start - 1) == k::GT && g.tok(spans::open_angle(g, start - 1) - 1) == kw(s::FOR) {
                start = spans::open_angle(g, start - 1) - 1;
            }
            if g.tok(start - 1).kind() == k::RB && g.tok(start - 2) == kw(s::CONST) {
                // `[const] Trait`
                start = attr::open_of(g, start - 1);
            }
            if signs.contains(&g.tok(start - 1)) {
                bounds.push(start);
            }
        }
    };
    let bound = [k::COLON, k::PLUS];
    let mut q = name + 1;
    if g.tok(q) == k::LT {
        let end = g.skip_angles(q);
        find(q, end, &bound);
        q = end;
    }
    let is_end = |q: u32| matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EQ | k::EOF);
    let next = |q: u32| {
        if g.tok(q) == k::LT {
            g.skip_angles(q)
        } else {
            g.behind_tree(q)
        }
    };
    if g.tok(q).kind() == k::LP {
        find(q, next(q), &[kw(s::IMPL)]);
    }
    let mut has_supers = g.tok(q) == k::COLON;
    while !is_end(q) {
        let from = q;
        while !is_end(q) && (q == from || g.tok(q) != kw(s::WHERE)) {
            q = next(q);
        }
        if has_supers || g.tok(from) == kw(s::WHERE) {
            find(from, q, &bound);
        }
        has_supers = false;
    }
    bounds
}

/// The name before the `:` that the bound at `q` stands behind.
pub fn bounded_name(g: &G, mut q: u32) -> Option<u32> {
    while g.tok(q) != k::COLON {
        q = match g.tok(q - 1).kind() {
            k::GT | k::SHR => spans::open_angle(g, q - 1),
            k::RP | k::RB => attr::open_of(g, q - 1),
            k::LC | k::RC | k::SEMI | k::EOF => return None,
            _ if g.tok(q) == kw(s::IMPL) => return None,
            _ => q - 1,
        };
    }
    (g.tok(q - 1).kind() == k::IDENT).then(|| g.tok(q - 1).payload())
}

/// `name = Type` in the `Trait<name = Type>` that begins at `bound`, or `Type` of `Fn() -> Type`.
fn item_in_bound(g: &G, bound: u32, name: u32) -> Option<std::ops::Range<u32>> {
    let end = g.skip_ty(bound);
    let is_named = |q: &u32| g.tok(*q).kind() == k::IDENT && g.tok(*q).payload() == name && g.tok(q + 1) == k::EQ;
    if let Some(q) = (bound..end).find(is_named) {
        return Some(q..g.skip_ty(q + 2));
    }
    let arrow = (bound..end).find(|q| g.tok(*q) == k::ARROW)?;
    Some(arrow + 1..g.skip_ty(arrow + 1))
}

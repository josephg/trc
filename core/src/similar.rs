//! What a name that is not found was meant to be: one that differs in a letter or two, or a field or an item of `Self`.
//! The words are those of `rustc_resolve::late::diagnostics` (MIT or Apache-2.0). Only for errors.
use crate::around::opener;
use crate::attr::open_of;
use crate::distance::best_match;
use crate::fail::{unless_wrong, Applicability, Edit, Labelled, Remark};
use crate::glob::*;
use crate::importable;
use crate::labels::Derived;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use std::collections::HashMap;

/// The names that each module has of its own, and each enum.
pub type Names = HashMap<Owner, Vec<u32>>;

/// Something in scope: its kind, and the token that it is defined at if that is no item.
struct Found {
    kind: &'static str,
    def: Def,
    tok: u32,
}

/// What is said of the name at `tok`, of which the first line is `cannot find WHAT `NAME` in ..`.
#[cold]
pub fn proposals(g: &G, msg: &str, tok: u32) -> Derived {
    if msg.starts_with("cannot find macro `")
        || msg.starts_with("cannot find derive macro `")
        || msg.starts_with("cannot find attribute `")
    {
        return Derived { notes: crate::similar_macros::proposals(g, msg, tok), ..Derived::default() };
    }
    let of_missing = || msg.strip_prefix("cannot find ")?.split(" `").next();
    // What is there is something else.
    let is_no_trait = msg.starts_with("expected trait, found ") && !msg.contains(" found self type ");
    let is_no_type = msg.starts_with("expected type, found module ");
    let is_other = is_no_trait || is_no_type;
    let of_other = is_other.then_some(if is_no_trait { "trait" } else { "type" });
    let Some(what) = of_other.or_else(of_missing) else {
        return Derived::default();
    };
    let name = msg.split('`').nth(1).unwrap_or("");
    if is_no_trait && name.contains("::") {
        return Derived::default();
    }
    let is_first = g.original(tok - 1) != k::PATH;
    let mut said = if is_first {
        of_self(g, what, name, tok).unwrap_or_default()
    } else {
        Derived::default()
    };
    let is_of_attribute = |open: u32| g.tok(open).kind() == k::LB && matches!(g.tok(open - 1), k::HASH | k::BANG);
    if what == "module or crate" && msg.ends_with("` in this scope") {
        if is_of_attribute(crate::around::opener(g, tok)) {
            return said;
        }
        let text = crate::labels::missing_crate(name);
        said.notes.push(Remark { level: "help", text, ..Remark::default() });
        return said;
    }
    if let Some(other) = bool_or_print(name) {
        said.notes.push(replaced(other.0, tok, other.1));
    }
    let Some((other, found)) = alike(g, msg, what, name, tok) else {
        return said;
    };
    // Nothing is meant by a name in its own definition.
    if is_within(g, tok, found.def) {
        return said;
    }
    // Of the first name of a path rustc keeps only the help.
    let is_whole = g.tok(tok + 1) != k::PATH;
    let local = (found.tok != 0 && found.def.is_none() && found.kind == "local variable").then_some(found.tok);
    if let Some(at) = local.filter(|_| other.strip_prefix('_') == Some(name)) {
        let places = vec![Labelled { tok: at, extent: Extent::Token, label: String::new() }];
        said.notes.push(note(format!("`{other}` defined here"), places));
        let why = format!("the leading underscore in `{other}` marks it as unused, consider renaming it to `{name}`");
        said.notes.push(replaced(&why, at, name));
        return said;
    }
    if is_whole && local.is_none() {
        let place = if found.def.is_none() {
            (found.tok != 0).then(|| Labelled { tok: found.tok, extent: Extent::Token, label: String::new() })
        } else {
            importable::place_of(g, found.def, String::new())
        };
        let text = format!("similarly named {} `{other}` defined here", found.kind);
        said.notes.extend(place.map(|place| note(text, vec![place])));
    }
    let article = if found.kind.starts_with(['a', 'e', 'i', 'o']) {
        "an"
    } else {
        "a"
    };
    let text = format!("{article} {} with a similar name exists", found.kind);
    said.notes.push(replaced(&text, tok, &other));
    said
}

/// Is `tok` a part of what defines `def`?
fn is_within(g: &G, tok: u32, def: Def) -> bool {
    let Some(place) = (def.is_some()).then(|| importable::place_of(g, def, String::new())).flatten() else {
        return false;
    };
    place.tok <= tok && unless_wrong(|| g.skip_item(place.tok)).is_some_and(|end| tok < end)
}

pub fn note(text: String, places: Vec<Labelled>) -> Remark {
    Remark { level: "note", text, places, ..Remark::default() }
}

fn help(text: &str, edit: Edit, applicability: Applicability) -> Remark {
    Remark {
        level: "help",
        text: text.into(),
        ways: vec![vec![edit]],
        applicability,
        ..Remark::default()
    }
}

/// The same where it is certain.
pub fn replaced_for_sure(text: &str, tok: u32, with: &str) -> Remark {
    Remark { applicability: Applicability::MachineApplicable, ..replaced(text, tok, with) }
}

/// `with` in the place of the token `tok`.
pub fn replaced(text: &str, tok: u32, with: &str) -> Remark {
    let edit = Edit { from: tok, to: tok + 1, is_behind: false, with: with.into() };
    help(text, edit, Applicability::MaybeIncorrect)
}

fn bool_or_print(name: &str) -> Option<(&'static str, &'static str)> {
    let is_bool = |word: &str| name.eq_ignore_ascii_case(word);
    match name {
        "printf" => Some(("you may have meant to use the `print` macro", "print!")),
        _ if is_bool("true") => Some(("you may want to use a bool value instead", "true")),
        _ if is_bool("false") => Some(("you may want to use a bool value instead", "false")),
        _ => None,
    }
}

/// The name in scope that is most like `name`, and what it is.
fn alike(g: &G, msg: &str, what: &str, name: &str, tok: u32) -> Option<(String, Found)> {
    let is_value = !matches!(what, "type" | "trait" | "struct, variant or union type");
    let mut found: HashMap<&str, Found> = HashMap::new();
    let is_item = |sym: &u32| sym & crate::mac::MACSYM == 0;
    let mut start = tok;
    if g.original(tok - 1) == k::PATH {
        while g.original(start - 1) == k::PATH && matches!(g.original(start - 2) & 63, k::IDENT | k::KW) {
            start -= 2;
        }
        let module = module_of_path(g, start, tok)?;
        for sym in names_of(g, module).into_iter().filter(is_item) {
            found.extend(item(g, what, sym, g.lookup(module, sym, is_value as usize)));
        }
    } else {
        let module = importable::module_around(g, tok, true);
        for sym in names_around(g, module).into_iter().filter(is_item) {
            found.extend(item(g, what, sym, g.scoped(module, sym, is_value as usize)));
        }
        if what == "type" || what == "struct, variant or union type" && msg.is_empty() {
            for sym in 0..s::NPRE {
                let def = crate::lookup::prim(sym);
                if dk(def) == d::TYPE {
                    found
                        .entry(g.name(sym))
                        .or_insert(Found { kind: "builtin type", def: Def::NONE, tok: 0 });
                }
            }
        }
        // The innermost comes first.
        for (sym, found_at, kind) in locals(g, tok).into_iter().rev() {
            let is_type = kind == "type parameter";
            let fits = if is_value {
                !is_type && !what.contains("constant") && what != "tuple struct or tuple variant"
            } else {
                is_type && what == "type"
            };
            if fits {
                found.insert(g.name(sym), Found { kind, def: Def::NONE, tok: found_at });
            }
        }
    }
    if g.tok(tok + 1) == k::PATH && start == tok {
        // `A::a`: not `a`.
        found.remove(g.name(g.tok(tok + 2).payload()));
    }
    let mut names: Vec<&str> = found.keys().copied().filter(|x| *x != "_").collect();
    names.sort_unstable();
    let best = best_match(&names, name, None).filter(|best| *best != name)?;
    let found = found.remove(best)?;
    // `const Y: X = X("ö")` does not mean itself.
    let place = (found.def.is_some()).then(|| crate::stability::def_at(g, found.def)).flatten();
    if place.is_some_and(|at| at < tok && unless_wrong(|| g.skip_item(at)).is_some_and(|end| tok < end) && is_value) {
        return None;
    }
    Some((best.to_string(), found))
}

fn item<'a>(g: &'a G, what: &str, sym: u32, def: Def) -> Option<(&'a str, Found)> {
    let is_needed = match what {
        "value" | "function" | "function, tuple struct or tuple variant" => importable::fits(g, "value", def),
        _ => importable::fits(g, what, def),
    };
    (def.is_some() && is_needed).then(|| (g.name(sym), Found { kind: importable::kind(g, def), def, tok: 0 }))
}

/// The module that the path from `start` leads to before `tok`.
fn module_of_path(g: &G, start: u32, tok: u32) -> Option<u32> {
    let mut module = importable::module_around(g, tok, false);
    let mut q = start + (g.original(start) == k::PATH) as u32;
    let mut is_first = true;
    while q < tok {
        let sym = g.original(q) >> 6;
        module = match sym {
            s::CRATE => g.root.peek(),
            s::SELF => module,
            s::SUPER => g.modules[module as usize].parent,
            _ => {
                let def = if is_first {
                    match g.scoped(module, sym, 0) {
                        Def::NONE => g.outside(module, sym),
                        def => def,
                    }
                } else {
                    g.lookup(module, sym, 0)
                };
                if dk(def) != d::MOD || def.is_none() {
                    return None;
                }
                di(def) as u32
            }
        };
        is_first = false;
        q += 2;
    }
    Some(module)
}

/// All names in `module` and those around it, and in the prelude.
fn names_around(g: &G, mut module: u32) -> Vec<u32> {
    let mut all = names_of(g, module);
    while g.modules[module as usize].block {
        module = g.modules[module as usize].parent;
        all.extend(names_of(g, module));
    }
    let prelude = if g.prel.peek() == 0 { NONE } else { g.prel_in(module) };
    if prelude != NONE {
        all.extend(names_of(g, prelude));
    }
    all
}

/// The names that a module has, also from globs.
pub fn names_of(g: &G, module: u32) -> Vec<u32> {
    let names = g.lenient.names_of_modules.get_or_init(|| {
        let mut all = Names::new();
        g.names.each(|e| {
            let (owner, name) = (e.owner(), e.sym());
            // Those of macros have a mark of their own.
            if name < SCOPE {
                all.entry(owner).or_default().push(name);
            }
        });
        all
    });
    let (mut open, mut seen, mut all) = (vec![Owner::from(module)], vec![], vec![]);
    while let Some(owner) = open.pop() {
        if seen.contains(&owner) {
            continue;
        }
        seen.push(owner);
        all.extend(names.get(&owner).into_iter().flatten());
        let Some(module) = owner.as_module() else {
            continue;
        };
        open.extend(g.globs_of(module).into_iter().filter_map(|target| match dk(target) {
            d::MOD => Some((di(target) as u32).into()),
            d::TYPE => Some(Owner::of_type(target.ty())),
            _ => None,
        }));
    }
    all
}

/// Variables and generic parameters that are in scope at `tok`, the innermost first: name, place and kind.
fn locals(g: &G, tok: u32) -> Vec<(u32, u32, &'static str)> {
    let mut all = vec![];
    if tok >= crate::X0 {
        return all;
    }
    // `is_beside`: `p` is in what stands before the statement or operand around, not in its head.
    let (mut p, mut is_beside, mut is_below) = (tok, false, false);
    // Of the variables of a fn an item within it sees nothing.
    let mut in_item = false;
    loop {
        p -= 1;
        let word = g.tok(p);
        match word.kind() {
            k::EOF => return all,
            k::SEMI | k::COMMA => is_beside = true,
            k::LP | k::LB | k::LC => (is_beside, is_below) = (false, word.kind() == k::LC),
            k::RC | k::RB | k::RP | k::NTC => {
                let open = open_of(g, p);
                let is_params = word.kind() == k::RP && g.tok(crate::spans::generics_of(g, open) - 2) == kw(s::FN);
                if !is_beside && is_params {
                    if !in_item {
                        parameters(g, open + 1, p, &mut all);
                    }
                    in_item = true;
                }
                is_beside |= word.kind() == k::RC;
                p = open;
            }
            k::GT if !is_beside => {
                if let Some(open) = generics_before(g, p) {
                    generics(g, open + 1, p, &mut all);
                    p = open;
                }
            }
            k::FATARROW if !is_beside && !in_item => {
                let end = p;
                p = arm_start(g, p);
                bindings(g, p, end, &mut all);
                is_beside = true;
            }
            k::OR if !is_beside && !in_item => {
                if let Some(open) = closure_before(g, p) {
                    parameters(g, open + 1, p, &mut all);
                    p = open;
                }
            }
            k::KW if !is_beside && !in_item && word == kw(s::IF) && is_guard(g, p) => {
                let end = p;
                p = arm_start(g, p);
                bindings(g, p, end, &mut all);
                is_beside = true;
            }
            k::KW if !in_item => {
                // `if let a = b { .. }`, but not `let a = { .. }`.
                let is_condition =
                    is_below && [kw(s::IF), kw(s::WHILE), k::ANDAND].contains(&g.tok(p - 1)) && word == kw(s::LET);
                let is_loop = is_below && word == kw(s::FOR);
                if is_beside && word == kw(s::LET) || !is_beside && (is_condition || is_loop) {
                    bindings(g, p + 1, tok, &mut all);
                }
            }
            _ => {}
        }
    }
}

/// Where the pattern that ends before `end` starts.
fn arm_start(g: &G, end: u32) -> u32 {
    let mut p = end;
    while !matches!(g.tok(p - 1).kind(), k::COMMA | k::LC | k::RC) {
        p = if closes(g.tok(p - 1)) { open_of(g, p - 1) } else { p - 1 };
    }
    p
}

/// Does the `if` at `p` stand between the pattern of an arm and its `=>`?
fn is_guard(g: &G, mut p: u32) -> bool {
    while !matches!(g.tok(p).kind(), k::LC | k::RC | k::SEMI | k::COMMA | k::EOF) {
        if g.tok(p) == k::FATARROW {
            return true;
        }
        let is_group = matches!(g.tok(p).kind(), k::LP | k::LB);
        p += if is_group { g.tok(p).payload() + 1 } else { 1 };
    }
    false
}

fn closes(word: u32) -> bool {
    matches!(word.kind(), k::RP | k::RB | k::RC)
}

/// The `<` of the parameters of an item that end with the `>` at `end`.
fn generics_before(g: &G, end: u32) -> Option<u32> {
    let (open, _) = g.back(end + 1).angles()?;
    let heads = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::TYPE];
    let is_item = g.tok(open - 1) == kw(s::IMPL) || heads.iter().any(|head| g.tok(open - 2) == kw(*head));
    is_item.then_some(open)
}

/// The `|` before the parameters of a closure that end with the one at `end`.
fn closure_before(g: &G, end: u32) -> Option<u32> {
    let mut q = end - 1;
    while g.tok(q) != k::OR {
        if matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::RC | k::SEMI | k::EOF) {
            return None;
        }
        q = if closes(g.tok(q)) { open_of(g, q) - 1 } else { q - 1 };
    }
    (!crate::spans::ends_operand(g.tok(q - 1))).then_some(q)
}

/// The names in the patterns of `a: A, (b, c): B`.
fn parameters(g: &G, from: u32, to: u32, all: &mut Vec<(u32, u32, &'static str)>) {
    let mut q = from;
    while q < to {
        let end = bindings(g, q, to, all);
        q = end;
        let mut depth = 0;
        while q < to && (g.tok(q) != k::COMMA || depth > 0) {
            match g.tok(q) {
                k::LT => depth += 1,
                k::GT => depth -= 1,
                k::SHR => depth -= 2,
                _ => {}
            }
            q = g.behind_tree(q);
        }
        q += 1;
    }
}

/// The type parameters and constants of `'a, A: B, const C: D`.
fn generics(g: &G, from: u32, to: u32, all: &mut Vec<(u32, u32, &'static str)>) {
    let mut depth = 0;
    let mut q = from;
    while q < to {
        let begins = depth == 0 && (q == from || g.tok(q - 1) == k::COMMA);
        if begins && g.tok(q) == kw(s::CONST) {
            all.push((g.tok(q + 1).payload(), q + 1, "const parameter"));
        } else if begins && g.tok(q).kind() == k::IDENT {
            all.push((g.tok(q).payload(), q, "type parameter"));
        }
        match g.tok(q) {
            k::LT => depth += 1,
            k::GT => depth -= 1,
            k::SHR => depth -= 2,
            _ => {}
        }
        q = g.behind_tree(q);
    }
}

/// The variables that the pattern at `from` makes. Returns its end, which is not behind `to`.
fn bindings(g: &G, from: u32, to: u32, all: &mut Vec<(u32, u32, &'static str)>) -> u32 {
    let mut q = from;
    let mut depth = 0;
    while q < to {
        let word = g.tok(q);
        match word.kind() {
            k::LP | k::LB | k::LC => depth += 1,
            k::RP | k::RB | k::RC => depth -= 1,
            k::EQ | k::SEMI | k::FATARROW => return q,
            k::COLON | k::COMMA if depth == 0 => return q,
            k::KW if word == kw(s::IN) || word == kw(s::IF) => return q,
            k::IDENT => {
                let next = g.tok(q + 1);
                let is_path = matches!(next.kind(), k::PATH | k::LP | k::LC | k::BANG) || g.tok(q - 1) == k::PATH;
                let is_field = next == k::COLON && depth > 0;
                let is_constant = g.name(word.payload()).starts_with(char::is_uppercase);
                if !is_path && !is_field && !is_constant {
                    all.push((word.payload(), q, "local variable"));
                }
            }
            _ => {}
        }
        if depth < 0 {
            return q;
        }
        q += 1;
    }
    to
}

/// What `Self` has of this name: the field `name`, or an item of the impl or trait around.
fn of_self(g: &G, what: &str, name: &str, tok: u32) -> Option<Derived> {
    let around = Around::of(g, tok)?;
    let is_call = what.starts_with("function");
    let is_value = is_call || what == "value";
    // `S { a }`
    let start = crate::numbers::shorthand(g, tok, tok + 1).map_or(String::new(), |edit| edit.with);
    let before = |text: &str, with: &str, applicability| {
        let edit = Edit::before(tok, format!("{start}{with}"));
        Derived {
            label: Some(String::new()),
            notes: vec![help(text, edit, applicability)],
            ..Derived::default()
        }
    };
    let field = is_value && around.has_field(g, name);
    let item = around.item(g, name).filter(|item| match g.tok(item - 1).payload() {
        s::TYPE => what == "type",
        _ => is_value,
    });
    if around.of_trait || field {
        if field {
            let text = "you might have meant to use the available field";
            return around.has_self.then(|| before(text, "self.", Applicability::MaybeIncorrect));
        }
        let item = item?;
        let (text, with) = match g.tok(item - 1).payload() {
            s::TYPE => ("use the associated type", "Self::"),
            s::CONST => ("use the associated `const`", "Self::"),
            _ => match (takes_self(g, item), is_call) {
                (true, true) if around.has_self => ("call the method", "self."),
                (true, false) if around.has_self => ("refer to the method", "self."),
                (true, true) => ("call the method with the fully-qualified path", "Self::"),
                (true, false) => ("refer to the method with the fully-qualified path", "Self::"),
                (false, true) => ("call the associated function", "Self::"),
                (false, false) => ("refer to the associated function", "Self::"),
            },
        };
        return Some(before(&format!("you might have meant to {text}"), with, Applicability::MachineApplicable));
    }
    let item = item.filter(|_| is_value)?;
    let maybe = Applicability::MaybeIncorrect;
    let mut said = match g.tok(item - 1).payload() {
        s::CONST => before("consider using the associated constant on `Self`", "Self::", maybe),
        _ if !is_call || takes_self(g, item) && !around.has_self => return None,
        _ if takes_self(g, item) => before("consider using the method on `Self`", "self.", maybe),
        _ => before("consider using the associated function on `Self`", "Self::", maybe),
    };
    said.label = None;
    Some(said)
}

/// The impl or trait around a body.
struct Around {
    /// The `{` of it.
    open: u32,
    /// The name of the type that it is for, or 0.
    of: u32,
    /// Is it a trait or its impl?
    of_trait: bool,
    /// Has the fn a `self`?
    has_self: bool,
}

impl Around {
    fn of(g: &G, tok: u32) -> Option<Around> {
        if tok >= crate::X0 {
            return None;
        }
        // The body of the fn, then what the fn is in.
        let mut open = opener(g, tok);
        loop {
            if matches!(g.tok(open).kind(), k::EOF) {
                return None;
            }
            if g.tok(open).kind() == k::LC && head(g, open, &[s::FN]).is_some() {
                break;
            }
            open = opener(g, open);
        }
        let name = head(g, open, &[s::FN])? + 1;
        let outer = opener(g, open);
        let item = head(g, outer, &[s::IMPL, s::TRAIT])?;
        let is_trait = g.tok(item) == kw(s::TRAIT);
        let of_impl = (item..outer).find(|q| g.tok(*q) == kw(s::FOR) && g.tok(*q + 1) != k::LT);
        let mut of = of_impl.unwrap_or(item) + 1;
        if g.tok(of) == k::LT && of_impl.is_none() {
            of = g.skip_angles(of);
        }
        Some(Around {
            open: outer,
            of: if is_trait { 0 } else { of },
            of_trait: is_trait || of_impl.is_some(),
            has_self: takes_self(g, name),
        })
    }

    /// Has the type a field of this name?
    fn has_field(&self, g: &G, name: &str) -> bool {
        let Some(sym) = g.syms.find(name).filter(|_| self.of != 0) else {
            return false;
        };
        let mut of = self.of;
        while g.tok(of) == k::AND || g.tok(of) == kw(s::MUT) {
            of += 1;
        }
        let def = g.scoped(importable::module_around(g, self.of, true), g.tok(of).payload(), 0);
        if g.tok(of).kind() != k::IDENT || g.tok(of + 1) == k::PATH || dk(def) != d::TYPE {
            return false;
        }
        let Some(adt) = g.adt(def.ty()).filter(|adt| !adt.is_enum()) else {
            return false;
        };
        (0..adt.nfields).any(|i| g.fields[(adt.fields + i) as usize].name == sym)
    }

    /// The token with the name of this item.
    fn item(&self, g: &G, name: &str) -> Option<u32> {
        let mut q = self.open + 1;
        while !matches!(g.tok(q).kind(), k::RC | k::EOF) {
            let is_item = [s::FN, s::CONST, s::TYPE].iter().any(|word| g.tok(q - 1) == kw(*word));
            if is_item && g.tok(q).kind() == k::IDENT && g.name(g.tok(q).payload()) == name {
                return Some(q);
            }
            q = g.behind_tree(q);
        }
        None
    }
}

/// The keyword, one of these, of the item whose body begins with the `{` at `open`.
fn head(g: &G, open: u32, words: &[u32]) -> Option<u32> {
    let mut q = open - 1;
    loop {
        let word = g.tok(q);
        match word.kind() {
            k::EOF | k::SEMI | k::LC | k::RC | k::LP | k::LB | k::FATARROW | k::EQ => return None,
            k::RP | k::RB => q = open_of(g, q),
            // `-> impl A`
            k::KW if words.iter().any(|x| word == kw(*x)) && g.tok(q - 1) != k::ARROW => return Some(q),
            _ => {}
        }
        q -= 1;
    }
}

/// Is the first parameter of the fn whose name is at `name` a `self`?
fn takes_self(g: &G, name: u32) -> bool {
    let mut open = name + 1;
    if g.tok(open) == k::LT {
        open = g.skip_angles(open);
    }
    let end = g.behind_tree(open);
    (open + 1..end)
        .take_while(|q| !matches!(g.tok(*q), k::COMMA | k::COLON))
        .any(|q| g.tok(q) == kw(s::SELF))
}

//! A place in a `HashMap`, an `Rc` or the like is assigned to or borrowed for a change: their traits `Index` and
//! `Deref` only show it. What is marked is all of the place, or the assignment.
use super::*;
use crate::fail::{Applicability, Edit, Remark};
use crate::marks::Extent;

/// What is changed: from `start` to `end`. `sign`: that of an assignment, whose value ends at `end`.
struct Change {
    start: u32,
    end: u32,
    sign: Option<u32>,
}

fn assigns(word: u32) -> bool {
    matches!(word.kind(), k::EQ | k::MULEQ..=k::OREQ)
}

/// Behind the fields and indices of the place that begins at `start`.
fn behind_place(g: &G, start: u32) -> u32 {
    let mut q = start;
    while g.tok(q) == k::STAR {
        q += 1;
    }
    q = g.behind_tree(q);
    loop {
        let is_field = g.tok(q) == k::DOT && !matches!(g.tok(q + 2).kind(), k::LP | k::PATH);
        q = match g.tok(q).kind() {
            k::LB => g.behind_tree(q),
            _ if is_field => q + 2,
            _ => return q,
        };
    }
}

/// The sign of the assignment around `at`, if that is in its value.
fn sign_before(g: &G, at: u32) -> Option<u32> {
    let mut sign = None;
    let mut q = at;
    loop {
        q -= 1;
        match g.tok(q).kind() {
            k::RP | k::RB | k::RC | k::NTC => q = crate::attr::open_of(g, q),
            k::LP | k::LB | k::LC | k::SEMI | k::COMMA | k::EOF | k::FATARROW => return sign,
            _ if g.tok(q) == kw(s::LET) => return None,
            _ if assigns(g.tok(q)) => sign = Some(q),
            _ => {}
        }
    }
}

/// What is changed at `at`: that is within the place, or behind it.
fn change(g: &G, at: u32, is_index: bool) -> Change {
    // The value of a block may be told of where that begins.
    let at = at + matches!(g.tok(at).kind(), k::LC | k::SEMI) as u32;
    let is_index_there = g.tok(at).kind() == k::LB;
    let sign = if is_index_there { None } else { sign_before(g, at) };
    let start = crate::attr::start_of(g, sign.unwrap_or(at));
    let is_sign = |q: &u32| matches!(g.tok(*q), k::AND | k::BANG | k::MINUS) || g.tok(*q) == kw(s::MUT);
    let start = (start..).find(|q| !is_sign(q)).unwrap();
    let end = behind_place(g, start);
    let sign = sign.or(Some(end).filter(|q| assigns(g.tok(*q))));
    // `m[&1][0] = 2` borrows `m[&1]`, which is what `[0]` is asked of.
    let has_index = || (start..at).any(|q| g.tok(q).kind() == k::LB);
    let is_behind_index = is_index_there && (!is_index || has_index());
    if let Some(sign) = sign.filter(|_| !is_behind_index) {
        return Change { start, end: g.skip_expr(sign + 1), sign: Some(sign) };
    }
    if g.tok(start - 1) == kw(s::MUT) && g.tok(start - 2) == k::AND {
        return Change { start: start - 2, end, sign: None };
    }
    let is_method = g.tok(at - 1) == k::DOT && g.tok(at).kind() == k::IDENT;
    let end = if is_behind_index {
        at
    } else if is_method {
        at - 1
    } else {
        end
    };
    Change { start, end, sign: None }
}

/// The `[` of `m[key]`, which is all there is from `start` to `end`.
fn only_index(g: &G, start: u32, end: u32) -> Option<u32> {
    let open = crate::attr::open_of(g, Some(end - 1).filter(|q| g.tok(*q).kind() == k::RB)?);
    (open > start).then_some(open)
}

impl Fx<'_> {
    /// Fails if `me` would have to be `DerefMut` or `IndexMut` for what is done with the place at `tk`.
    #[cold]
    pub(super) fn not_changeable(&self, tr: TraitId, me: Ty, args: Ty, tk: u32) {
        let g = self.g;
        let is_index = self.lang_trait(La::INDEX_MUT) == Some(tr);
        if !is_index && self.lang_trait(La::DEREF_MUT) != Some(tr) {
            return;
        }
        // The borrow checker comes when all types are known.
        let name = self.tn(me).replace("{integer}", "i32").replace("{float}", "f64");
        let of = name.split('<').next();
        let what = match of {
            _ if is_index => format!("data in an index of `{name}`"),
            Some(count @ ("Rc" | "Arc")) => format!("data in an `{count}`"),
            _ => format!("data in dereference of `{name}`"),
        };
        let change = change(g, tk, is_index);
        let e = if change.sign.is_some() {
            CompileError::new(change.start, format!("cannot assign to {what}")).with_code(594)
        } else {
            CompileError::new(change.start, format!("cannot borrow {what} as mutable")).with_code(596)
        };
        let e = e.marking(Extent::UpTo(change.end));
        if !is_index {
            let missing = "trait `DerefMut` is required to modify through a dereference, but it is not implemented for";
            e.help(format!("{missing} `{name}`")).raise();
        }
        let missing = "trait `IndexMut` is required to modify indexed content, but it is not implemented for";
        let mut e = e.help(format!("{missing} `{name}`"));
        if !matches!(of, Some("HashMap" | "BTreeMap")) {
            e.raise();
        }
        let ways = self.of_map(&name, me, args, &change);
        if ways.is_empty() {
            e = e.help(format!("to modify a `{name}`, use `.get_mut()`, `.insert()` or the entry API"));
        }
        for (text, way) in ways {
            let applicability = Applicability::MaybeIncorrect;
            e = e.remark(Remark { level: "help", text, ways: vec![way], applicability, ..Remark::default() });
        }
        e.raise()
    }

    /// The methods of the map `me` that do what `change` was meant to do.
    fn of_map(&self, name: &str, me: Ty, args: Ty, change: &Change) -> Vec<(String, Vec<Edit>)> {
        let g = self.g;
        let Change { start, end, sign } = *change;
        let replaced = |from: u32, to: u32, with: &str| Edit { from, to, is_behind: false, with: with.into() };
        let place_end = match sign {
            Some(sign) if g.tok(sign) == k::EQ => sign,
            None if g.tok(end) == k::DOT && g.tok(start) != k::AND => end,
            _ => return vec![],
        };
        let Some(open) = only_index(g, start, place_end) else {
            return vec![];
        };
        let close = place_end - 1;
        if sign.is_none() {
            let behind = g.behind_tree(end + 2);
            let way = vec![
                replaced(start, start, "if let Some(val) = "),
                replaced(open, open + 1, ".get_mut("),
                replaced(close, close + 1, ") { val"),
                Edit::behind(behind - 1, "; }"),
            ];
            return vec![(format!("to modify a `{name}` use `.get_mut()`"), way)];
        }
        // With the space before the value.
        let value = place_end + 1;
        let first = String::from_utf8_lossy(&g.src[g.offset(value)..g.offset(value) + g.text_len(value)]);
        let changed = |before: &str, method: &str, between: &str, after: &str| {
            let mut way = vec![
                replaced(open, open + 1, method),
                replaced(close, value + 1, &format!("{between}{first}")),
                Edit::behind(end - 1, after),
            ];
            if !before.is_empty() {
                way.insert(0, replaced(start, start, before));
            }
            way
        };
        let key = match self.lk_any(self.sh(me)) {
            Lt::App(_, from, _) => self.sh(self.telem(self.sh(me), from, 0)),
            _ => Ty::NONE,
        };
        let by = match self.lk_any(self.sh(args)) {
            Lt::Tuple(from, 2) => self.sh(self.telem(self.sh(args), from, 1)),
            _ => Ty::NONE,
        };
        let mut ways = vec![];
        let (key, by) = (self.tn(key), self.tn(by));
        let bare = |name: &str| name.trim_start_matches('&').to_string();
        let lent = |name: &str| name.len() - name.trim_start_matches('&').len();
        let is_of_map = (start..open).all(|q| g.tok(q).kind() != k::LB);
        if is_of_map && bare(&key) == bare(&by) {
            // The key itself, not a reference to it.
            let written = (open + 1..close).take_while(|q| g.tok(*q) == k::AND).count();
            let extra = lent(&by).saturating_sub(lent(&key));
            let (gone, stars) = if written >= extra {
                (extra, 0)
            } else {
                (written, if lent(&key) == 0 { extra - written } else { 0 })
            };
            let sign = format!("{}{}", "*".repeat(stars), "&".repeat(lent(&key).saturating_sub(lent(&by))));
            let first = open + 1 + gone as u32;
            let with_key = |before: &str, method: &str, between: &str, after: &str| {
                let mut way = changed(before, &format!("{method}{sign}"), between, after);
                let at = way.len() - 3;
                way[at].to = first;
                way
            };
            let insert = with_key("", ".insert(", ", ", ")");
            ways.push((format!("use `.insert()` to insert a value into a `{name}`"), insert));
            let entry = with_key("let val = ", ".entry(", ").insert_entry(", ")");
            ways.push((format!("use the entry API to modify a `{name}` for more flexibility"), entry));
        }
        let existing = changed("if let Some(val) = ", ".get_mut(", ") { *val = ", "; }");
        ways.push((format!("use `.get_mut()` to modify an existing key in a `{name}`"), existing));
        ways
    }
}

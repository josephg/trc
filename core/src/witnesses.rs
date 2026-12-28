//! All patterns that a `match` leaves out, for its error: the search in `exh` ends at the first. As in
//! rustc_pattern_analysis, whose order and choice this follows: where constructors are missing only those are named,
//! and what else may be uncovered below the others is not.
use super::*;

/// A pattern for values that no row covers.
#[derive(Clone)]
pub(super) struct Witness {
    pub text: String,
    /// It is written as `_`.
    is_wild: bool,
    /// The variants in it, from the outside to the inside.
    pub variants: Vec<VariantId>,
    /// Types in it that no list of patterns can cover, with what is said about that.
    pub special: Vec<(Ty, Special)>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Special {
    /// `usize` and `isize`: behind the last or before the first number.
    Beyond,
    /// `str`, and enums of other crates with `#[non_exhaustive]`.
    Open,
    /// There is no value of it, but it is behind a reference.
    Empty,
}

/// What a value may be made with.
#[derive(Clone)]
enum Ctor {
    /// The one that a tuple, a struct or a reference has.
    Only,
    Variant(VariantId),
    Range(Pt, Pt),
    /// So many elements from the start and from the end, and whether there may be more between them.
    Seq(u32, u32, bool),
    /// Text with this hash and length.
    Str(i128, i128),
    /// Nothing better is known than `_`.
    Any(Option<Special>),
}

impl Witness {
    pub fn plain(text: &str) -> Witness {
        Witness { text: text.into(), ..wild() }
    }
}

fn wild() -> Witness {
    Witness { text: "_".into(), is_wild: true, variants: vec![], special: vec![] }
}

impl Cx<'_> {
    /// Values for the columns that no row covers: one list for each kind of them.
    pub(super) fn witnesses(&mut self, cols: &[Col], rows: Vec<Row>) -> Vec<Vec<Witness>> {
        let cost = 1 + rows.len() as u32;
        if self.fuel < cost || rows.iter().any(|row| row.iter().all(|x| *x == NONE)) {
            return vec![];
        }
        self.fuel -= cost;
        let rows = self.spread(rows);
        if cols.is_empty() {
            return if rows.is_empty() { vec![vec![]] } else { vec![] };
        }
        let (col, rest) = (cols[0], &cols[1..]);
        let heads: Vec<Pn> = rows
            .iter()
            .map(|row| row[0])
            .filter(|x| *x != NONE)
            .map(|x| self.n[x as usize])
            .collect();
        let (present, mut missing, empty) = self.constructors(col, &heads);
        if !col.valid && !(col.top && matches!(empty[..], [Ctor::Any(_)])) {
            missing.extend(empty.iter().cloned());
        }
        if missing.is_empty() && !(present.is_empty() && !empty.is_empty()) {
            return present.iter().flat_map(|ctor| self.within(col, rest, &rows, ctor)).collect();
        }
        if !missing.is_empty() && present.is_empty() && !col.top {
            missing = vec![Ctor::Any(None)];
        } else if let Some(open) = missing.iter().find(|ctor| matches!(ctor, Ctor::Any(Some(Special::Open)))) {
            missing = vec![open.clone()];
        }
        let unasked = rows.iter().filter(|row| row[0] == NONE).map(|row| row[1..].to_vec()).collect();
        let others = self.witnesses(rest, unasked);
        let mut out = vec![];
        for ctor in &missing {
            let parts = self.places(col, ctor).iter().map(|part| self.anything(part)).collect();
            let first = self.written(col, ctor, parts);
            out.extend(others.iter().map(|more| [&[first.clone()], &more[..]].concat()));
        }
        out
    }

    /// `_` for a value of this place.
    fn anything(&self, col: &Col) -> Witness {
        let has_none = col.ty != Ty::NONE && self.empty(col.ty, 0);
        Witness {
            special: has_none.then_some((col.ty, Special::Empty)).into_iter().collect(),
            ..wild()
        }
    }

    /// Goes into values that are made with `ctor`, for which some row asks.
    fn within(&mut self, col: Col, rest: &[Col], rows: &[Row], ctor: &Ctor) -> Vec<Vec<Witness>> {
        let parts = self.places(col, ctor);
        let is_reference = mods(col.ty) != 0;
        let mut inner = vec![];
        for row in rows {
            let mut new = vec![NONE; parts.len()];
            if row[0] != NONE && is_reference {
                // What is behind a reference has no node of its own for that.
                new[0] = row[0];
            } else if row[0] != NONE {
                let node = self.n[row[0] as usize];
                if !self.fits(col.ty, &node, ctor) {
                    continue;
                }
                let mut at = row[0] + 1;
                while at < row[0] + node.len {
                    let part = self.n[at as usize];
                    let place = match ctor {
                        Ctor::Seq(a, b, _) if part.fi >= node.a as u32 => a + b - (node.a + node.b) as u32 + part.fi,
                        _ => part.fi,
                    };
                    new[place as usize] = at;
                    at += part.len;
                }
            }
            new.extend(&row[1..]);
            inner.push(new);
        }
        let cols = [&parts[..], rest].concat();
        let found = self.witnesses(&cols, inner);
        found
            .into_iter()
            .map(|mut parts_and_rest| {
                let more = parts_and_rest.split_off(parts.len());
                let first = self.written(col, ctor, parts_and_rest);
                [&[first], &more[..]].concat()
            })
            .collect()
    }

    /// The places within a value that is made with `ctor`.
    fn places(&self, col: Col, ctor: &Ctor) -> Vec<Col> {
        let behind = |ty, valid| Col { ty, valid, top: false };
        match ctor {
            Ctor::Only if mods(col.ty) != 0 => vec![behind(self.g.deref(col.ty).1, false)],
            Ctor::Only => self.fields(col, None),
            Ctor::Variant(v) => self.fields(col, Some(*v)),
            Ctor::Seq(a, b, _) => {
                let (Tk::Array(el, _) | Tk::Slice(el)) = self.g.tys[col.ty] else {
                    return vec![];
                };
                vec![behind(el, col.valid); (a + b) as usize]
            }
            _ => vec![],
        }
    }

    /// Does a row with this node ask for values made with `ctor`?
    fn fits(&self, ty: Ty, node: &Pn, ctor: &Ctor) -> bool {
        match *ctor {
            Ctor::Variant(v) => node.a as u32 == v.bits(),
            Ctor::Range(from, to) => {
                let of_node = Cx::range_of(self.g, ty, node);
                of_node.0 <= from && to <= of_node.1
            }
            Ctor::Seq(a, b, _) if node.x != 0 => (node.a + node.b) as u32 <= a + b,
            Ctor::Seq(a, b, open) => (node.a + node.b) as u32 == a + b && !open,
            Ctor::Str(hash, len) => (node.a, node.b) == (hash, len),
            _ => true,
        }
    }

    /// With what values of the column are made: what the rows ask for, what they do not, and of the latter apart that
    /// of which there is no value.
    fn constructors(&self, col: Col, heads: &[Pn]) -> (Vec<Ctor>, Vec<Ctor>, Vec<Ctor>) {
        let (mut present, mut missing, mut empty) = (vec![], vec![], vec![]);
        let g = self.g;
        let ty = col.ty;
        let only = |has_no_value: bool| match (heads.is_empty(), has_no_value) {
            (false, _) => (vec![Ctor::Only], vec![], vec![]),
            (true, true) => (vec![], vec![], vec![Ctor::Only]),
            (true, false) => (vec![], vec![Ctor::Only], vec![]),
        };
        if ty == Ty::NONE {
            // A field of an empty type that is not seen from here.
            return (vec![Ctor::Any(None)], vec![], vec![]);
        }
        if mods(ty) != 0 {
            let is_reference = self.g.deref(ty).0 <= MUTREF;
            // Pointers are compared with constants, so there is always one more.
            return if is_reference {
                only(false)
            } else {
                (vec![], vec![Ctor::Any(Some(Special::Open))], vec![])
            };
        }
        if ty == t::NEVER {
            return (vec![], vec![], vec![Ctor::Any(Some(Special::Empty))]);
        }
        let is_number = is_int(ty) || ty == t::CHAR || ty == t::BOOL;
        if is_number {
            self.ranges(ty, heads, &mut present, &mut missing);
            if ty == t::BOOL {
                // `true` comes first.
                missing.reverse();
            }
            return (present, missing, empty);
        }
        match g.tys[ty] {
            _ if g.adt(ty).is_some_and(|a| a.is_enum()) => {
                let a = *g.adt(ty).unwrap();
                let is_open = a.der & crate::attr::OPEN != 0 && self.open_enum(ty);
                if a.nvariants == 0 && !is_open {
                    return (vec![], vec![], vec![Ctor::Any(Some(Special::Empty))]);
                }
                for v in a.variants.run(a.nvariants) {
                    let has_none = |field: &Col| field.ty != Ty::NONE && self.empty(field.ty, 0);
                    if heads.iter().any(|node| node.a as u32 == v.bits()) {
                        present.push(Ctor::Variant(v));
                    } else if self.fields(col, Some(v)).iter().any(has_none) {
                        empty.push(Ctor::Variant(v));
                    } else {
                        missing.push(Ctor::Variant(v));
                    }
                }
                if is_open {
                    missing.push(Ctor::Any(Some(Special::Open)));
                }
            }
            Tk::Array(el, n) => self.lengths(Some(n.or_many()), el, heads, (&mut present, &mut missing, &mut empty)),
            Tk::Slice(el) => self.lengths(None, el, heads, (&mut present, &mut missing, &mut empty)),
            Tk::Tuple(..) | Tk::Struct(_) | Tk::App(..) => return only(self.empty(ty, 0)),
            _ => {
                for node in heads.iter().filter(|node| node.k == pn::STR) {
                    let is_new = |ctor: &Ctor| !matches!(ctor, Ctor::Str(a, b) if (*a, *b) == (node.a, node.b));
                    if present.iter().all(is_new) {
                        present.push(Ctor::Str(node.a, node.b));
                    }
                }
                // Floats, and what has no patterns of its own.
                missing.push(Ctor::Any(Some(Special::Open)));
            }
        }
        (present, missing, empty)
    }

    /// The numbers between two neighbouring bounds of rows.
    fn ranges(&self, ty: Ty, heads: &[Pn], present: &mut Vec<Ctor>, missing: &mut Vec<Ctor>) {
        let (lo, hi) = Cx::bounds(self.g, ty);
        let asked: Vec<(Pt, Pt)> = heads.iter().map(|node| Cx::range_of(self.g, ty, node)).collect();
        let mut cuts: Vec<Pt> = asked.iter().flat_map(|range| [range.0, range.1]).chain([lo, hi]).collect();
        if ty == t::CHAR {
            cuts.extend([(0xd800, false), (0xe000, false)]);
        }
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            if ty == t::CHAR && from.0 >= 0xd800 && to.0 <= 0xe000 {
                continue;
            }
            let is_asked = asked.iter().any(|range| range.0 <= from && to <= range.1);
            // What nobody asks for stays in one piece.
            if is_asked {
                present.push(Ctor::Range(from, to));
            } else {
                missing.push(Ctor::Range(from, to));
            }
        }
    }

    /// The lengths of a slice or an array, up to the one beyond which nothing changes.
    fn lengths(
        &self,
        len: Option<u32>,
        el: Ty,
        heads: &[Pn],
        (present, missing, empty): (&mut Vec<Ctor>, &mut Vec<Ctor>, &mut Vec<Ctor>),
    ) {
        let (mut from_start, mut from_end, mut longest) = (0, 0, 1);
        for node in heads {
            if node.x != 0 {
                from_start = from_start.max(node.a as u32);
                from_end = from_end.max(node.b as u32);
            } else {
                longest = longest.max(node.a as u32 + 1);
            }
        }
        from_start += longest.saturating_sub(from_start + from_end);
        let mut kinds: Vec<Ctor> = match len {
            Some(_) => vec![],
            None => (0..from_start + from_end).map(|n| Ctor::Seq(n, 0, false)).collect(),
        };
        kinds.push(match len {
            Some(n) if from_start + from_end >= n => Ctor::Seq(n, 0, false),
            _ => Ctor::Seq(from_start, from_end, true),
        });
        for kind in kinds {
            let Ctor::Seq(a, b, _) = kind else { continue };
            let covers = |node: &Pn| {
                let least = (node.a + node.b) as u32;
                least == a + b || node.x != 0 && least <= a + b
            };
            if heads.iter().any(covers) {
                present.push(kind);
            } else if a + b != 0 && self.empty(el, 0) {
                empty.push(kind);
            } else {
                missing.push(kind);
            }
        }
    }

    /// The pattern of `ctor` with these patterns in its places.
    fn written(&self, col: Col, ctor: &Ctor, parts: Vec<Witness>) -> Witness {
        let g = self.g;
        let mut variants: Vec<VariantId> = vec![];
        let mut special = vec![];
        let mut is_wild = false;
        let list = |parts: &[Witness]| parts.iter().map(|x| &x.text[..]).collect::<Vec<_>>().join(", ");
        let text = match *ctor {
            Ctor::Only if mods(col.ty) != 0 => {
                let is_mut = g.deref(col.ty).0 == MUTREF;
                format!("&{}{}", if is_mut { "mut " } else { "" }, parts[0].text)
            }
            Ctor::Only => match g.adt(col.ty) {
                None if parts.len() == 1 => format!("({},)", parts[0].text),
                None => format!("({})", list(&parts)),
                Some(a) => written_fields(g, g.name(a.name).into(), a.kind, a.fields, &parts),
            },
            Ctor::Variant(v) => {
                variants.push(v);
                let a = g.adt(col.ty).unwrap();
                let x = &g.variants[v];
                let name = if matches!(g.name(a.name), "Option" | "Result") && g.in_lib(a.module) {
                    g.name(x.name).to_string()
                } else {
                    format!("{}::{}", g.name(a.name), g.name(x.name))
                };
                written_fields(g, name, x.kind, x.fields, &parts)
            }
            Ctor::Range(from, to) => {
                let (lo, hi) = Cx::bounds(self.g, col.ty);
                let largest = Cx::largest(g, col.ty);
                is_wild = (from, to) == (lo, hi) && col.ty == t::ISIZE;
                if (from, to) != (lo, hi) && (from.0 > largest || (from.0, to.0) == (-INF, -largest - 1)) {
                    special.push((col.ty, Special::Beyond));
                }
                if is_wild {
                    "_".into()
                } else {
                    Cx::show_range(self.g, col.ty, from, to)
                }
            }
            Ctor::Seq(a, _, true) => {
                let (mut start, mut end) = parts.split_at(a as usize);
                // The length of an array is known: `[x, _, ..]` is `[x, ..]`.
                if matches!(g.itself(col.ty), Some(Tk::Array(..))) {
                    while let [others @ .., last] = start {
                        if !last.is_wild {
                            break;
                        }
                        start = others;
                    }
                    while let [first, others @ ..] = end {
                        if !first.is_wild {
                            break;
                        }
                        end = others;
                    }
                }
                let texts = start
                    .iter()
                    .map(|x| &x.text[..])
                    .chain([".."])
                    .chain(end.iter().map(|x| &x.text[..]));
                format!("[{}]", texts.collect::<Vec<_>>().join(", "))
            }
            Ctor::Seq(..) => format!("[{}]", list(&parts)),
            Ctor::Str(..) => "_".into(),
            Ctor::Any(why) => {
                is_wild = true;
                special.extend(why.map(|why| (col.ty, why)));
                "_".into()
            }
        };
        for part in parts {
            variants.extend(part.variants);
            special.extend(part.special);
        }
        Witness { text, is_wild, variants, special }
    }

    /// `usize::MAX` and `isize::MAX`, or beyond all numbers of the others.
    pub(super) fn largest(g: &G, ty: Ty) -> i128 {
        match ty {
            t::USIZE | t::ISIZE => (1i128 << (8 * g.layout(ty).size - is_signed(ty) as u32)) - 1,
            _ => i128::MAX,
        }
    }
}

/// `S { a: 1, .. }`, `S(1, _)` or `S`.
fn written_fields(g: &G, name: String, kind: Form, first: FieldId, parts: &[Witness]) -> String {
    match kind {
        Form::Named => {
            let known = parts.iter().enumerate().filter(|(_, part)| !part.is_wild);
            let mut list: Vec<String> = known
                .map(|(i, part)| format!("{}: {}", g.name(g.fields[first.nth(i as u32)].name), part.text))
                .collect();
            if list.len() < parts.len() {
                list.push("..".into());
            }
            format!("{name} {{ {} }}", list.join(", "))
        }
        Form::Tuple if !parts.is_empty() => {
            let list: Vec<&str> = parts.iter().map(|x| &x.text[..]).collect();
            format!("{name}({})", list.join(", "))
        }
        _ => name,
    }
}

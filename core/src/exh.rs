//! Are the patterns of a `match` exhaustive, and is that of a `let` irrefutable? After rustc_pattern_analysis: a matrix of the rows
//! and the places they look at is taken apart column by column, until no row is left (a value nobody covers) or no column.
//! `match_` settles the common cases while it reads; the rest waits here until the types of the body are known.
use super::{*, pat::{order, pn, Pn}};

/// Patterns to check: the nodes of each row follow each other. `ty`: of the scrutinee; `valid`: it is known to hold a value, so that
/// variants of empty types cannot be there.
pub struct Chk { ty: Ty, valid: bool, tk: u32, what: u8, nodes: Vec<Pn> }
pub const MATCH: u8 = 0; pub const LET: u8 = 1; pub const PARAM: u8 = 2; pub const FOR: u8 = 3;
/// A place. `ty`: NONE if nothing may be known about it. `top`: the scrutinee itself.
#[derive(Clone, Copy)]
struct Col { ty: Ty, valid: bool, top: bool }
type Row = Vec<u32>; // per column a node, or NONE
struct Cx<'a> { g: &'a G, n: &'a [Pn], module: u32, fuel: u32, tk: u32 }
/// Beyond the last `usize` or `isize`, however large these are.
const INF: i128 = 1 << 80;
/// Between two numbers: before this one, or behind the last of all.
type Pt = (i128, bool);
fn after(v: i128) -> Pt { if v == i128::MAX { (v, true) } else { (v + 1, false) } }

impl Fx<'_> {
    /// Has this type no value, as far as one can see here?
    #[cold]
    pub(super) fn no_value(&self, ty: Ty) -> bool { Cx { g: self.g, n: &[], module: self.module, fuel: 0, tk: 0 }.empty(ty, 0) }
    /// All patterns of a `match` have been read, those of arms with guards are gone; the nodes of the others start at `k0`.
    pub(super) fn covered(&mut self, e: E, k0: usize, tk: u32, valid: bool) {
        if !self.sure(k0) { let nodes = self.pn[k0..].to_vec(); self.chk.push(Chk { ty: e.ty(), valid, tk, what: MATCH, nodes }); }
        self.pn.truncate(k0);
    }
    /// Is something that matches everything among the rows, or each variant without conditions on its fields?
    fn sure(&self, k0: usize) -> bool {
        let (mut i, mut mask, mut all) = (k0, 0u128, 0u128);
        while i < self.pn.len() {
            let x = self.pn[i];
            match x.k {
                pn::WILD => return true,
                pn::REC if x.len == 1 => return true,
                pn::OR => { i += 1; continue; }
                pn::VAR => {
                    let a = &self.g.adts[self.g.variants[x.a as usize].adt as usize];
                    if a.nvariants > 128 { return false; }
                    all = u128::MAX >> (128 - a.nvariants);
                    if x.len == 1 { mask |= 1 << (x.a as u32 - a.variants); }
                }
                pn::NUM if x.x == 0 && x.a == x.b && x.ty == t::BOOL => { all = 3; mask |= 1 << x.a; }
                _ => {}
            }
            i += x.len as usize;
        }
        all != 0 && mask == all
    }
    /// The pattern of something other than a `match` must match everything.
    #[inline]
    pub(super) fn irrefutable(&mut self, ty: Ty, k0: usize, tk: u32, what: u8) { if self.pn.len() > k0 { self.irref(ty, k0, tk, what); } }
    #[inline(never)]
    fn irref(&mut self, ty: Ty, k0: usize, tk: u32, what: u8) {
        if self.pn[k0..].iter().any(|x| x.k != pn::REC) { let nodes = self.pn[k0..].to_vec(); self.chk.push(Chk { ty, valid: true, tk, what, nodes }); }
        self.pn.truncate(k0);
    }
    #[inline(never)]
    pub(super) fn check_matches(&mut self) {
        for mut c in std::mem::take(&mut self.chk) {
            for x in &mut c.nodes { if x.ty != NONE { x.ty = self.norm(x.ty, true); } }
            let ty = self.norm(c.ty, true);
            let mut rows = vec![];
            let mut i = 0;
            while i < c.nodes.len() { rows.push(vec![i as u32]); i += c.nodes[i].len as usize; }
            let mut cx = Cx { g: self.g, n: &c.nodes, module: self.module, fuel: 20_000_000, tk: c.tk };
            let Some(w) = cx.find(&[Col { ty, valid: c.valid, top: true }], rows) else { continue };
            let w = &w[0];
            fail(c.tk, match c.what {
                MATCH if c.nodes.is_empty() => format!("non-exhaustive patterns: type `{}` is non-empty", self.g.tyname(ty)),
                MATCH => format!("non-exhaustive patterns: `{w}` not covered"),
                LET => format!("refutable pattern in local binding: `{w}` not covered"),
                PARAM => format!("refutable pattern in function argument: `{w}` not covered"),
                _ => format!("refutable pattern in `for` loop binding: `{w}` not covered"),
            });
        }
    }
}

impl Cx<'_> {
    /// Values for the columns that no row covers.
    fn find(&mut self, cols: &[Col], mut rows: Vec<Row>) -> Option<Vec<String>> {
        let cost = 1 + rows.len() as u32;
        if self.fuel < cost { fail(self.tk, "unsupported: patterns too complex to check"); }
        self.fuel -= cost;
        if cols.is_empty() { return rows.is_empty().then(Vec::new); }
        if rows.iter().any(|r| r.iter().all(|x| *x == NONE)) { return None; }
        if rows.iter().any(|r| self.is(r[0], pn::OR) || self.is(r[0], pn::WILD)) { rows = self.spread(rows); }
        if rows.iter().any(|r| r.iter().all(|x| *x == NONE)) { return None; }
        let mut c = cols[0];
        let head = rows.iter().map(|r| r[0]).find(|x| *x != NONE).map(|i| self.n[i as usize]);
        let mut pre = String::new();
        // What is behind a reference may be anything.
        if head.is_some() && c.ty != NONE { while mods(c.ty) != 0 { let (k, to) = self.g.deref(c.ty); pre.push_str(if k == MUTREF { "&mut " } else { "&" }); c = Col { ty: to, valid: false, top: false }; } }
        let rest = &cols[1..];
        // Something no row asks for: only those are left that do not look.
        let missing = |s: &mut Self, w: String| { let l = rows.iter().filter(|r| r[0] == NONE).map(|r| r[1..].to_vec()).collect(); let mut v = s.find(rest, l)?; v.insert(0, format!("{pre}{w}")); Some(v) };
        // The fields `f..f + n` of rows whose node `is` right, then the other columns.
        if c.ty == NONE || mods(c.ty) != 0 { return missing(self, "_".into()); }
        match head.map(|h| h.k) {
            Some(pn::NUM) => return self.numbers(c, rest, &rows, &pre),
            Some(pn::STR) => return missing(self, "_".into()),
            _ => {}
        }
        let g = self.g;
        match g.tys[c.ty as usize] {
            _ if c.ty == t::NEVER => if c.valid || c.top { None } else { missing(self, "_".into()) },
            Tk::Enum(_) | Tk::App(..) | Tk::Struct(_) if g.adt(c.ty).is_some_and(|a| a.kind == 3) => {
                let a = *g.adt(c.ty).unwrap();
                if a.nvariants == 0 { return if c.valid || c.top { None } else { missing(self, "_".into()) }; }
                let mut used = vec![0u8; a.nvariants as usize]; // 2: whatever its fields are
                for r in &rows { if r[0] != NONE { let x = &self.n[r[0] as usize]; let u = &mut used[(x.a as u32 - a.variants) as usize]; *u = (*u).max(if x.len == 1 && rest.is_empty() { 2 } else { 1 }); } }
                let show = |v: u32| { let x = &g.variants[v as usize]; format!("{}::{}", g.name(a.name), g.name(x.name)) };
                let hold = |v: u32, l: &[String]| { let x = &g.variants[v as usize]; match x.kind { 0 => self::fields(g, show(v), x.fields, l), 1 => format!("{}({})", show(v), l.join(", ")), _ => show(v) } };
                for i in 0..a.nvariants {
                    let v = a.variants + i;
                    if used[i as usize] != 0 { continue; }
                    let fs = self.fields(c, v);
                    if c.valid && fs.iter().any(|f| f.ty != NONE && self.empty(f.ty, 0)) { continue; }
                    return missing(self, match g.variants[v as usize].kind { 0 if !fs.is_empty() => format!("{} {{ .. }}", show(v)), _ => hold(v, &vec!["_".into(); fs.len()]) });
                }
                for i in 0..a.nvariants {
                    let v = a.variants + i;
                    if used[i as usize] != 1 { continue; }
                    let fs = self.fields(c, v);
                    if let Some((l, more)) = self.inside(&fs, rest, &rows, |x| x.a as u32 == v, |_, f| Some(f)) { return Some(join(format!("{pre}{}", hold(v, &l)), more)); }
                }
                None
            }
            Tk::Tuple(..) | Tk::Struct(_) | Tk::App(..) => {
                let fs = self.fields(c, NONE);
                if head.is_none() { return if c.valid && self.empty(c.ty, 0) { None } else { missing(self, "_".into()) }; }
                let (l, more) = self.inside(&fs, rest, &rows, |_| true, |_, f| Some(f))?;
                Some(join(format!("{pre}{}", match g.adt(c.ty) { None => format!("({}{})", l.join(", "), if l.len() == 1 { "," } else { "" }), Some(a) if a.kind == 1 => format!("{}({})", g.name(a.name), l.join(", ")), Some(a) => self::fields(g, g.name(a.name).to_string(), a.fields, &l) }), more))
            }
            Tk::Array(el, n) => self.seq(c, el, Some(n), rest, &rows, &pre, head.is_some()),
            Tk::Slice(el) => self.seq(c, el, None, rest, &rows, &pre, head.is_some()),
            _ => missing(self, "_".into()),
        }
    }
    fn is(&self, i: u32, k: u8) -> bool { i != NONE && self.n[i as usize].k == k }
    /// One row for each alternative.
    fn spread(&self, rows: Vec<Row>) -> Vec<Row> {
        let mut out = Vec::with_capacity(rows.len() * 2);
        for r in rows { self.spread1(r, &mut out); }
        out
    }
    fn spread1(&self, mut r: Row, out: &mut Vec<Row>) {
        if self.is(r[0], pn::WILD) { r[0] = NONE; }
        if !self.is(r[0], pn::OR) { out.push(r); return; }
        let mut j = r[0] + 1;
        let end = r[0] + self.n[r[0] as usize].len;
        while j < end { let mut x = r.clone(); x[0] = j; self.spread1(x, out); j += self.n[j as usize].len; }
    }
    /// The places of the fields of a struct, a tuple or variant `v`.
    fn fields(&self, c: Col, v: u32) -> Vec<Col> {
        let g = self.g;
        // What is in a union need not be a value of its type.
        let col = |ty: Ty| Col { ty, valid: c.valid && !g.is_union(c.ty), top: false };
        let (a, args): (u32, &[Ty]) = match g.tys[c.ty as usize] {
            Tk::Tuple(a, n) => return g.tylist.slice(a as usize, n as usize).iter().map(|t| col(*t)).collect(),
            Tk::App(a, s, n) => (a, g.tylist.slice(s as usize, n as usize)),
            Tk::Struct(a) | Tk::Enum(a) => (a, &[]),
            _ => return vec![],
        };
        crate::ceval::fields(g, a);
        let (f, n) = if v == NONE { let a = &g.adts[a as usize]; (a.fields, a.nfields) } else { let v = &g.variants[v as usize]; (v.fields, v.nfields) };
        // That a field is empty is not known where it cannot be seen.
        (f..f + n).map(|i| { let x = &g.fields[i as usize]; let ty = g.subst(x.ty, args); col(if v == NONE && !g.sees(x.vis & !LEAK, self.module) && self.empty(ty, 0) { NONE } else { ty }) }).collect()
    }
    /// Is there no value of this type, as far as one can see here?
    fn empty(&self, ty: Ty, depth: u32) -> bool {
        if ty == t::NEVER { return true; }
        if ty == NONE || mods(ty) != 0 || ty < t::NPRIM || ty & LOCAL != 0 || depth > 40 { return false; }
        let g = self.g;
        let c = Col { ty, valid: true, top: false };
        match g.tys[ty as usize] {
            Tk::Array(e, n) => n != 0 && self.empty(e, depth + 1),
            Tk::Tuple(..) | Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                if let Some(a) = g.adt(ty).filter(|a| a.kind == 3) { return (a.variants..a.variants + a.nvariants).all(|v| self.fields_of(c, v, depth)); }
                self.fields_of(c, NONE, depth)
            }
            _ => false,
        }
    }
    fn fields_of(&self, c: Col, v: u32, depth: u32) -> bool {
        let g = self.g;
        let (a, args): (u32, &[Ty]) = match g.tys[c.ty as usize] {
            Tk::Tuple(a, n) => return g.tylist.slice(a as usize, n as usize).iter().any(|t| self.empty(*t, depth + 1)),
            Tk::App(a, s, n) => (a, g.tylist.slice(s as usize, n as usize)),
            Tk::Struct(a) | Tk::Enum(a) => (a, &[]),
            _ => return false,
        };
        crate::ceval::fields(g, a);
        if g.is_union(c.ty) { return false; }
        let (f, n) = if v == NONE { let a = &g.adts[a as usize]; (a.fields, a.nfields) } else { let v = &g.variants[v as usize]; (v.fields, v.nfields) };
        (f..f + n).any(|i| { let x = &g.fields[i as usize]; (v != NONE || g.sees(x.vis & !LEAK, self.module)) && self.empty(g.subst(x.ty, args), depth + 1) })
    }
    /// Goes into one constructor, with the places `fs`: the rows whose node `fits` or that do not look. `at`: which place a part of the node is for.
    fn inside(&mut self, fs: &[Col], rest: &[Col], rows: &[Row], fits: impl Fn(&Pn) -> bool, at: impl Fn(&Pn, u32) -> Option<u32>) -> Option<(Vec<String>, Vec<String>)> {
        let mut cols = fs.to_vec();
        cols.extend(rest);
        let mut l = vec![];
        for r in rows {
            let mut new = vec![NONE; fs.len()];
            if r[0] != NONE {
                let x = &self.n[r[0] as usize];
                if !fits(x) { continue; }
                let (mut j, end) = (r[0] + 1, r[0] + x.len);
                while j < end { let y = &self.n[j as usize]; if let Some(i) = at(x, y.fi) { new[i as usize] = j; } j += y.len; }
            }
            new.extend(&r[1..]);
            l.push(new);
        }
        let mut w = self.find(&cols, l)?;
        let more = w.split_off(fs.len());
        Some((w, more))
    }
    #[allow(clippy::too_many_arguments)]
    fn seq(&mut self, c: Col, el: Ty, len: Option<u32>, rest: &[Col], rows: &[Row], pre: &str, looked: bool) -> Option<Vec<String>> {
        // Lengths beyond which nothing changes: as many from the start and from the end as some row looks at.
        let (mut p, mut s, mut fixed) = (0, 0, 0);
        for r in rows { if r[0] != NONE { let x = &self.n[r[0] as usize]; if x.x != 0 { p = p.max(x.a as u32); s = s.max(x.b as u32); } else { fixed = fixed.max(x.a as u32 + 1); } } }
        let hollow = self.empty(el, 0) && c.valid;
        let mut kinds = vec![]; // (from the start, from the end, more between them)
        match len {
            Some(n) => { if !looked { if hollow && n != 0 { return None; } kinds.push((0, 0, n != 0)); } else if fixed != 0 || p + s >= n { kinds.push((n, 0, false)); } else { kinds.push((p, s, true)); } }
            None => { if fixed > p + s { p = fixed - s; } for n in 0..p + s { kinds.push((n, 0, false)); } kinds.push((p, s, true)); }
        }
        for miss in [true, false] { for &(a, b, open) in &kinds {
            let n = a + b;
            let fits = |x: &Pn| { let k = (x.a + x.b) as u32; if x.x != 0 { k <= n } else { k == n && (!open || len.is_some()) } };
            let seen = rows.iter().any(|r| r[0] != NONE && fits(&self.n[r[0] as usize]));
            if seen == miss { continue; }
            if miss && hollow && n != 0 { continue; }
            let show = |l: &[String]| { let mut l = l.to_vec(); if open { l.insert(a as usize, "..".into()); } format!("{pre}[{}]", l.join(", ")) };
            if miss {
                let l = rows.iter().filter(|r| r[0] == NONE).map(|r| r[1..].to_vec()).collect();
                let w = self.find(rest, l)?;
                return Some(join(show(&vec!["_".to_string(); n as usize]), w));
            }
            let fs = vec![Col { ty: el, valid: c.valid, top: false }; n as usize];
            // A row with a gap looks at its last elements from the end.
            if let Some((l, more)) = self.inside(&fs, rest, rows, fits, |x, f| Some(if f < x.a as u32 { f } else { n - (x.a + x.b) as u32 + f })) { return Some(join(show(&l), more)); }
        } }
        None
    }
    fn numbers(&mut self, c: Col, rest: &[Col], rows: &[Row], pre: &str) -> Option<Vec<String>> {
        let ty = c.ty;
        let (lo, hi) = match ty { t::BOOL => (0, 2), t::CHAR => (0, 0x11_0000), t::USIZE => (0, INF), t::ISIZE => (-INF, INF), t::I128 | t::U128 => (i128::MIN, i128::MAX), _ => { let bits = 8 * self.g.layout(ty).size; if is_signed(ty) { (-(1i128 << (bits - 1)), 1 << (bits - 1)) } else { (0, 1 << bits) } } };
        let (lo, hi): (Pt, Pt) = ((lo, false), (hi, is_wide(ty)));
        let num = |v: i128| if is_signed(ty) || is_wide(ty) { order(ty, v) } else { v as u64 as i128 };
        let range = |x: &Pn| (if x.x & pn::NOLO != 0 { lo } else { (num(x.a), false) }, if x.x & pn::NOHI != 0 { hi } else if x.x & pn::EXCL != 0 { (num(x.b), false) } else { after(num(x.b)) });
        // Surrogates are no characters.
        let mut l: Vec<(Pt, Pt)> = if ty == t::CHAR { vec![((0xd800, false), (0xe000, false))] } else { vec![] };
        l.extend(rows.iter().filter(|r| r[0] != NONE).map(|r| range(&self.n[r[0] as usize])));
        let mut cuts: Vec<Pt> = l.iter().flat_map(|x| [x.0, x.1]).chain([lo, hi]).collect();
        l.sort_unstable();
        let mut at = lo;
        let mut gap = None;
        for x in &l { if x.0 > at { gap = Some((at, x.0)); break; } at = at.max(x.1); }
        if gap.is_none() && at < hi { gap = Some((at, hi)); }
        let show = |a: Pt, b: Pt| {
            if is_wide(ty) {
                let one = |v: i128| match v { i128::MIN if ty == t::I128 => "i128::MIN".into(), i128::MAX => format!("{}::MAX", self.g.tyname(ty)), _ if ty == t::U128 => format!("{}_u128", order(ty, v) as u128), _ => format!("{v}_i128") };
                let last = if b.1 { b.0 } else { b.0 - 1 };
                return format!("{pre}{}", if a.0 == last { one(last) } else if b.1 { format!("{}..", one(a.0)) } else { format!("{}..={}", one(a.0), one(last)) });
            }
            let (a, b) = (a.0, b.0);
            let one = |v: i128| if ty == t::CHAR { format!("{:?}", char::from_u32(v as u32).unwrap_or('\u{fffd}')) } else if ty == t::BOOL { (v == 1).to_string() } else { let bits = 8 * self.g.layout(ty).size; let n = self.g.tyname(ty); if v == if is_signed(ty) { -(1i128 << (bits - 1)) } else { -1 } { format!("{n}::MIN") } else if v == (1i128 << (bits - is_signed(ty) as u32)) - 1 { format!("{n}::MAX") } else { format!("{v}_{n}") } };
            let last = if a < 0xe000 && b == 0xe000 && ty == t::CHAR { 0xd7ff } else { b - 1 };
            format!("{pre}{}", if a == -INF { format!("..{}", one(b)) } else if b == INF { format!("{}..", one(if ty == t::USIZE && a > 0 && a > u32::MAX as i128 || ty == t::ISIZE && a > i32::MAX as i128 { (1i128 << (8 * self.g.layout(ty).size - is_signed(ty) as u32)) - 1 } else { a })) } else if a == last { one(a) } else { format!("{}..={}", one(a), one(last)) })
        };
        if let Some((a, b)) = gap {
            let w = show(a, b);
            let l = rows.iter().filter(|r| r[0] == NONE).map(|r| r[1..].to_vec()).collect();
            return Some(join(w, self.find(rest, l)?));
        }
        if rest.is_empty() { return None; }
        cuts.sort_unstable(); cuts.dedup();
        for x in cuts.windows(2) {
            let (a, b) = (x[0], x[1]);
            if ty == t::CHAR && a.0 >= 0xd800 && b.0 <= 0xe000 { continue; }
            if let Some((_, more)) = self.inside(&[], rest, rows, |x| { let r = range(x); r.0 <= a && b <= r.1 }, |_, _| None) { return Some(join(show(a, b), more)); }
        }
        None
    }
}
fn join(w: String, mut more: Vec<String>) -> Vec<String> { more.insert(0, w); more }
fn fields(g: &G, name: String, f: u32, l: &[String]) -> String {
    if l.is_empty() { return name; }
    format!("{name} {{ {} }}", l.iter().enumerate().map(|(i, x)| format!("{}: {x}", g.name(g.fields[f as usize + i].name))).collect::<Vec<_>>().join(", "))
}

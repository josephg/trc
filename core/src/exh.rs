//! Are the patterns of a `match` exhaustive, and is that of a `let` irrefutable? After rustc_pattern_analysis: a matrix
//! of the rows and the places they look at is taken apart column by column, until no row is left (a value nobody
//! covers) or no column. `match_` settles the common cases while it reads; the rest waits here until the types of the
//! body are known.
use super::{
    pat::{order, pn, Pn},
    *,
};
use std::collections::HashMap;

#[path = "ranges.rs"]
mod ranges;

/// Patterns to check: the nodes of each row follow each other. `ty`: of the scrutinee; `valid`: it is known to hold a
/// value, so that variants of empty types cannot be there.
pub struct Chk {
    ty: Ty,
    valid: bool,
    tk: u32,
    what: u8,
    nodes: Vec<Pn>,
}
pub const MATCH: u8 = 0;
pub const LET: u8 = 1;
pub const PARAM: u8 = 2;
pub const FOR: u8 = 3;
/// A place. `ty`: NONE if nothing may be known about it. `top`: the scrutinee itself.
#[derive(Clone, Copy)]
struct Col {
    ty: Ty,
    valid: bool,
    top: bool,
}
type Row = Vec<u32>; // per column a node, or NONE
struct Cx<'a> {
    g: &'a G,
    /// What the bounds in scope say of a type.
    nz: Option<&'a std::cell::RefCell<&'a mut dyn FnMut(Ty) -> Ty>>,
    n: &'a [Pn],
    module: u32,
    fuel: u32,
    tk: u32,
    /// Only values count that the last row covers, which is no row like the others: see `useful`.
    led: bool,
}
/// Beyond the last `usize` or `isize`, however large these are.
const INF: i128 = 1 << 80;
/// Between two numbers: before this one, or behind the last of all.
type Pt = (i128, bool);
fn after(v: i128) -> Pt {
    if v == i128::MAX {
        (v, true)
    } else {
        (v + 1, false)
    }
}

impl Fx<'_> {
    /// Has this type no value, as far as one can see here?
    #[cold]
    pub(super) fn has_none(&self, ty: Ty) -> bool {
        self.none_from(ty, self.module)
    }
    /// The same as seen from a module, or if that is `NONE` by one who sees all fields.
    pub(super) fn none_from(&self, ty: Ty, module: u32) -> bool {
        Cx { g: self.g, nz: None, n: &[], module, fuel: 0, tk: 0, led: false }.empty(ty, 0)
    }
    /// All patterns of a `match` have been read, those of arms with guards are gone; the nodes of the others start at
    /// `k0`.
    pub(super) fn covered(&mut self, e: E, k0: usize, tk: u32, valid: bool) {
        if !self.sure(k0) {
            let nodes = self.pn[k0..].to_vec();
            self.chk.push(Chk { ty: e.ty(), valid, tk, what: MATCH, nodes });
        }
        if self.lnt.is_some() {
            self.note_arms(tk, e.ty(), valid);
        }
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
                pn::OR => {
                    i += 1;
                    continue;
                }
                pn::VAR => {
                    let a = &self.g.adts[self.g.variants[x.a as usize].adt as usize];
                    if a.nvariants > 128 {
                        return false;
                    }
                    all = u128::MAX >> (128 - a.nvariants);
                    if x.len == 1 {
                        mask |= 1 << (x.a as u32 - a.variants);
                    }
                }
                pn::NUM if x.x == 0 && x.a == x.b && x.ty == t::BOOL => {
                    all = 3;
                    mask |= 1 << x.a;
                }
                _ => {}
            }
            i += x.len as usize;
        }
        all != 0 && mask == all
    }
    /// The pattern of something other than a `match` must match everything.
    #[inline]
    pub(super) fn irrefutable(&mut self, ty: Ty, k0: usize, tk: u32, what: u8) {
        if self.pn.len() > k0 {
            self.irref(ty, k0, tk, what);
        }
    }
    #[inline(never)]
    fn irref(&mut self, ty: Ty, k0: usize, tk: u32, what: u8) {
        if self.lnt.is_some() {
            self.note_arm(tk, tk, k0, false);
            self.note_arms(tk, ty, true);
        }
        if self.pn[k0..].iter().any(|x| x.k != pn::REC) {
            let nodes = self.pn[k0..].to_vec();
            self.chk.push(Chk { ty, valid: true, tk, what, nodes });
        }
        self.pn.truncate(k0);
    }
    #[inline(never)]
    pub(super) fn check_matches(&mut self) {
        for mut c in std::mem::take(&mut self.chk) {
            for x in &mut c.nodes {
                if x.ty != NONE {
                    x.ty = self.norm(x.ty, true);
                }
            }
            let ty = self.norm(c.ty, true);
            let mut rows = vec![];
            let mut i = 0;
            while i < c.nodes.len() {
                rows.push(vec![i as u32]);
                i += c.nodes[i].len as usize;
            }
            let (g, module) = (self.g, self.module);
            let mut nz = |t| {
                let t = self.nz(t);
                self.norm(t, true)
            };
            let nz = std::cell::RefCell::new(&mut nz as &mut dyn FnMut(Ty) -> Ty);
            let mut cx = Cx { g, nz: Some(&nz), n: &c.nodes, module, fuel: 20_000_000, tk: c.tk, led: false };
            let Some(w) = cx.find(&[Col { ty, valid: c.valid, top: true }], rows) else {
                continue;
            };
            let w = &w[0];
            let refutable = |of: &str| (format!("refutable pattern in {of}"), format!("pattern `{w}` not covered"));
            let (first, label) = match c.what {
                    MATCH if c.nodes.is_empty() => {
                        (format!("non-exhaustive patterns: type `{}` is non-empty", self.g.tyname(ty)), String::new())
                    }
                    MATCH => {
                        (format!("non-exhaustive patterns: `{w}` not covered"), format!("pattern `{w}` not covered"))
                    }
                    LET => refutable("local binding"),
                    PARAM => refutable("function argument"),
                    _ => refutable("`for` loop binding"),
            };
            CompileError::new(c.tk, first).label(label).raise();
        }
    }
}

impl Cx<'_> {
    /// Values for the columns that no row covers.
    fn find(&mut self, cols: &[Col], mut rows: Vec<Row>) -> Option<Vec<String>> {
        let cost = 1 + rows.len() as u32;
        if self.led {
            return self.find_led(cols, rows);
        }
        if self.fuel < cost {
            fail(self.tk, "unsupported: patterns too complex to check");
        }
        self.fuel -= cost;
        if cols.is_empty() {
            return rows.is_empty().then(Vec::new);
        }
        if rows.iter().any(|r| r.iter().all(|x| *x == NONE)) {
            return None;
        }
        if rows.iter().any(|r| self.is(r[0], pn::OR) || self.is(r[0], pn::WILD)) {
            rows = self.spread(rows);
        }
        if rows.iter().any(|r| r.iter().all(|x| *x == NONE)) {
            return None;
        }
        self.split(cols, rows)
    }
    /// The same if the last row says which values count.
    fn find_led(&mut self, cols: &[Col], mut rows: Vec<Row>) -> Option<Vec<String>> {
        let cost = 1 + rows.len() as u32;
        // Then nothing is said about it.
        if self.fuel < cost {
            return any(cols);
        }
        self.fuel -= cost;
        let mut lead = rows.pop().unwrap();
        if rows.iter().any(|r| r.iter().all(|x| *x == NONE)) {
            return None;
        }
        if cols.is_empty() {
            return rows.is_empty().then(Vec::new);
        }
        if self.is(lead[0], pn::WILD) {
            lead[0] = NONE;
        }
        if self.is(lead[0], pn::OR) {
            let mut l = vec![];
            self.spread1(lead, &mut l);
            return l.into_iter().find_map(|r| {
                let mut x = rows.clone();
                x.push(r);
                self.find_led(cols, x)
            });
        }
        if rows.iter().any(|r| self.is(r[0], pn::OR) || self.is(r[0], pn::WILD)) {
            rows = self.spread(rows);
        }
        if rows.iter().any(|r| r.iter().all(|x| *x == NONE)) {
            return None;
        }
        rows.push(lead);
        self.split(cols, rows)
    }
    /// What the first column asks for decides how to go on.
    fn split(&mut self, cols: &[Col], rows: Vec<Row>) -> Option<Vec<String>> {
        let mut c = cols[0];
        // Does the last row ask for something here? Then what it does not ask for does not count.
        let lead = if self.led {
            rows.last().map(|r| r[0]).filter(|x| *x != NONE)
        } else {
            None
        };
        let head = rows.iter().map(|r| r[0]).find(|x| *x != NONE).map(|i| self.n[i as usize]);
        let mut pre = String::new();
        // What is behind a reference may be anything.
        if head.is_some() && c.ty != NONE {
            while mods(c.ty) != 0 {
                let (k, to) = self.g.deref(c.ty);
                pre.push_str(if k == MUTREF { "&mut " } else { "&" });
                c = Col { ty: to, valid: false, top: false };
            }
        }
        let rest = &cols[1..];
        // Something no row asks for: only those are left that do not look.
        let missing = |s: &mut Self, w: String| {
            if lead.is_some() {
                return None;
            }
            let l = rows.iter().filter(|r| r[0] == NONE).map(|r| r[1..].to_vec()).collect();
            let mut v = s.find(rest, l)?;
            v.insert(0, format!("{pre}{w}"));
            Some(v)
        };
        // The fields `f..f + n` of rows whose node `is` right, then the other columns.
        if c.ty == NONE || mods(c.ty) != 0 {
            if lead.is_some() {
                return any(cols);
            }
            return missing(self, "_".into());
        }
        match head.map(|h| h.k) {
            Some(pn::NUM) => return self.numbers(c, rest, &rows, &pre),
            Some(pn::STR) => {
                let Some(q) = lead else {
                    return missing(self, "_".into());
                };
                let q = self.n[q as usize];
                let (_, more) = self.inside(&[], rest, &rows, |x| x.a == q.a && x.b == q.b, |_, _| None)?;
                return Some(join("_".into(), more));
            }
            _ => {}
        }
        let g = self.g;
        match g.tys[c.ty as usize] {
            _ if c.ty == t::NEVER => {
                if c.valid || c.top {
                    None
                } else {
                    missing(self, "_".into())
                }
            }
            Tk::Enum(_) | Tk::App(..) | Tk::Struct(_) if g.adt(c.ty).is_some_and(|a| a.is_enum()) => {
                let a = *g.adt(c.ty).unwrap();
                let more = a.der & crate::attr::OPEN != 0 && self.open_enum(c.ty);
                if a.nvariants == 0 && !more {
                    return if c.valid || c.top {
                        None
                    } else {
                        missing(self, "_".into())
                    };
                }
                let mut used = vec![0u8; a.nvariants as usize]; // 2: whatever its fields are
                for r in &rows {
                    if r[0] != NONE {
                        let x = &self.n[r[0] as usize];
                        let u = &mut used[(x.a as u32 - a.variants) as usize];
                        *u = (*u).max(if x.len == 1 && rest.is_empty() && !self.led {
                            2
                        } else {
                            1
                        });
                    }
                }
                let show = |v: u32| {
                    let x = &g.variants[v as usize];
                    if matches!(g.name(a.name), "Option" | "Result") && g.in_lib(a.module) {
                        g.name(x.name).into()
                    } else {
                        format!("{}::{}", g.name(a.name), g.name(x.name))
                    }
                };
                let hold = |v: u32, l: &[String]| {
                    let x = &g.variants[v as usize];
                    match x.kind {
                        0 => self::fields(g, show(v), x.fields, l),
                        1 => format!("{}({})", show(v), l.join(", ")),
                        _ => show(v),
                    }
                };
                for i in 0..a.nvariants {
                    let v = a.variants + i;
                    if used[i as usize] != 0 || lead.is_some() {
                        continue;
                    }
                    let fs = self.fields(c, v);
                    if c.valid && fs.iter().any(|f| f.ty != NONE && self.empty(f.ty, 0)) {
                        continue;
                    }
                    return missing(
                        self,
                        match g.variants[v as usize].kind {
                            0 if !fs.is_empty() => format!("{} {{ .. }}", show(v)),
                            _ => hold(v, &vec!["_".into(); fs.len()]),
                        },
                    );
                }
                // There may be more of them one day.
                if more && lead.is_none() {
                    return missing(self, "_".into());
                }
                for i in 0..a.nvariants {
                    let v = a.variants + i;
                    if used[i as usize] != 1 {
                        continue;
                    }
                    let fs = self.fields(c, v);
                    if let Some((l, more)) = self.inside(&fs, rest, &rows, |x| x.a as u32 == v, |_, f| Some(f)) {
                        return Some(join(format!("{pre}{}", hold(v, &l)), more));
                    }
                }
                None
            }
            Tk::Tuple(..) | Tk::Struct(_) | Tk::App(..) => {
                let fs = self.fields(c, NONE);
                if head.is_none() {
                    return if c.valid && self.empty(c.ty, 0) {
                        None
                    } else {
                        missing(self, "_".into())
                    };
                }
                let (l, more) = self.inside(&fs, rest, &rows, |_| true, |_, f| Some(f))?;
                Some(join(
                    format!(
                        "{pre}{}",
                        match g.adt(c.ty) {
                            None => format!("({}{})", l.join(", "), if l.len() == 1 { "," } else { "" }),
                            Some(a) if a.kind == 1 => format!("{}({})", g.name(a.name), l.join(", ")),
                            Some(a) => self::fields(g, g.name(a.name).to_string(), a.fields, &l),
                        }
                    ),
                    more,
                ))
            }
            Tk::Array(el, n) => self.seq(c, el, Some(n), rest, &rows, &pre, head.is_some()),
            Tk::Slice(el) => self.seq(c, el, None, rest, &rows, &pre, head.is_some()),
            _ => {
                if lead.is_some() {
                    any(cols)
                } else {
                    missing(self, "_".into())
                }
            }
        }
    }
    fn is(&self, i: u32, k: u8) -> bool {
        i != NONE && self.n[i as usize].k == k
    }
    /// One row for each alternative.
    fn spread(&self, rows: Vec<Row>) -> Vec<Row> {
        let mut out = Vec::with_capacity(rows.len() * 2);
        for r in rows {
            self.spread1(r, &mut out);
        }
        out
    }
    fn spread1(&self, mut r: Row, out: &mut Vec<Row>) {
        if self.is(r[0], pn::WILD) {
            r[0] = NONE;
        }
        if !self.is(r[0], pn::OR) {
            out.push(r);
            return;
        }
        let mut j = r[0] + 1;
        let end = r[0] + self.n[r[0] as usize].len;
        while j < end {
            let mut x = r.clone();
            x[0] = j;
            self.spread1(x, out);
            j += self.n[j as usize].len;
        }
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
        let (f, n) = if v == NONE {
            let a = &g.adts[a as usize];
            (a.fields, a.nfields)
        } else {
            let v = &g.variants[v as usize];
            (v.fields, v.nfields)
        };
        // That a field is empty is not known where it cannot be seen. For a lint, nor in another crate, which may say
        // `#[non_exhaustive]`.
        (f..f + n)
            .map(|i| {
                let x = &g.fields[i as usize];
                let ty = g.subst(x.ty, args);
                let ty = match self.nz {
                    Some(f) if g.hasj(ty) => (f.borrow_mut())(ty),
                    _ => ty,
                };
                col(
                    if (v == NONE && !g.sees(x.vis & !LEAK, self.module)
                        || self.led && a < g.base.adts && !g.only_std())
                        && self.empty(ty, 0)
                    {
                        NONE
                    } else {
                        ty
                    },
                )
            })
            .collect()
    }
    /// Is the enum `ty` one of another crate with `#[non_exhaustive]`?
    fn open_enum(&self, ty: Ty) -> bool {
        let g = self.g;
        let i = match g.tys[ty as usize] {
            Tk::App(a, ..) | Tk::Enum(a) => a,
            _ => return false,
        };
        i < g.base.adts && g.adts[i as usize].der & crate::attr::OPEN != 0 && g.own(self.tk)
    }
    /// Is there no value of this type, as far as one can see here?
    fn empty(&self, ty: Ty, depth: u32) -> bool {
        if ty == t::NEVER {
            return true;
        }
        if ty == NONE || mods(ty) != 0 || ty < t::NPRIM || ty & LOCAL != 0 || depth > 40 {
            return false;
        }
        let g = self.g;
        let c = Col { ty, valid: true, top: false };
        match g.tys[ty as usize] {
            Tk::Array(e, n) => n != 0 && self.empty(e, depth + 1),
            Tk::Tuple(..) | Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {
                if let Some(a) = g.adt(ty).filter(|a| a.is_enum()) {
                    return !(a.nvariants == 0 && self.open_enum(ty))
                        && (a.variants..a.variants + a.nvariants).all(|v| self.fields_of(c, v, depth));
                }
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
        if g.is_union(c.ty) {
            return false;
        }
        let (f, n) = if v == NONE {
            let a = &g.adts[a as usize];
            (a.fields, a.nfields)
        } else {
            let v = &g.variants[v as usize];
            (v.fields, v.nfields)
        };
        (f..f + n).any(|i| {
            let x = &g.fields[i as usize];
            (v != NONE || self.module == NONE || g.sees(x.vis & !LEAK, self.module))
                && self.empty(g.subst(x.ty, args), depth + 1)
        })
    }
    /// Goes into one constructor, with the places `fs`: the rows whose node `fits` or that do not look. `at`: which
    /// place a part of the node is for.
    fn inside(
        &mut self,
        fs: &[Col],
        rest: &[Col],
        rows: &[Row],
        fits: impl Fn(&Pn) -> bool,
        at: impl Fn(&Pn, u32) -> Option<u32>,
    ) -> Option<(Vec<String>, Vec<String>)> {
        let mut cols = fs.to_vec();
        cols.extend(rest);
        let mut l = vec![];
        for (i, r) in rows.iter().enumerate() {
            let mut new = vec![NONE; fs.len()];
            if r[0] != NONE {
                let x = &self.n[r[0] as usize];
                if !fits(x) {
                    if self.led && i + 1 == rows.len() {
                        return None;
                    }
                    continue;
                }
                let (mut j, end) = (r[0] + 1, r[0] + x.len);
                while j < end {
                    let y = &self.n[j as usize];
                    if let Some(i) = at(x, y.fi) {
                        new[i as usize] = j;
                    }
                    j += y.len;
                }
            }
            new.extend(&r[1..]);
            l.push(new);
        }
        let mut w = self.find(&cols, l)?;
        let more = w.split_off(fs.len());
        Some((w, more))
    }
    #[allow(clippy::too_many_arguments)]
    fn seq(
        &mut self,
        c: Col,
        el: Ty,
        len: Option<u32>,
        rest: &[Col],
        rows: &[Row],
        pre: &str,
        looked: bool,
    ) -> Option<Vec<String>> {
        // Lengths beyond which nothing changes: as many from the start and from the end as some row looks at.
        let (mut p, mut s, mut fixed) = (0, 0, 0);
        for r in rows {
            if r[0] != NONE {
                let x = &self.n[r[0] as usize];
                if x.x != 0 {
                    p = p.max(x.a as u32);
                    s = s.max(x.b as u32);
                } else {
                    fixed = fixed.max(x.a as u32 + 1);
                }
            }
        }
        let hollow = self.empty(el, 0) && c.valid;
        let mut kinds = vec![]; // (from the start, from the end, more between them)
        match len {
            Some(n) => {
                if hollow && n != 0 {
                    return None;
                }
                if !looked {
                    kinds.push((0, 0, n != 0));
                } else if fixed != 0 || p + s >= n {
                    kinds.push((n, 0, false));
                } else {
                    kinds.push((p, s, true));
                }
            }
            None => {
                if fixed > p + s {
                    p = fixed - s;
                }
                for n in 0..p + s {
                    kinds.push((n, 0, false));
                }
                kinds.push((p, s, true));
            }
        }
        for miss in [true, false] {
            for &(a, b, open) in &kinds {
                let n = a + b;
                let fits = |x: &Pn| {
                    let k = (x.a + x.b) as u32;
                    if x.x != 0 {
                        k <= n
                    } else {
                        k == n && (!open || len.is_some())
                    }
                };
                let seen = rows.iter().any(|r| r[0] != NONE && fits(&self.n[r[0] as usize]));
                if seen == miss || miss && self.led && rows.last().unwrap()[0] != NONE {
                    continue;
                }
                if miss && hollow && n != 0 {
                    continue;
                }
                let show = |l: &[String]| {
                    let mut l = l.to_vec();
                    if open {
                        l.insert(a as usize, "..".into());
                    }
                    format!("{pre}[{}]", l.join(", "))
                };
                if miss {
                    let l = rows.iter().filter(|r| r[0] == NONE).map(|r| r[1..].to_vec()).collect();
                    let w = self.find(rest, l)?;
                    return Some(join(show(&vec!["_".to_string(); n as usize]), w));
                }
                let fs = vec![Col { ty: el, valid: c.valid, top: false }; n as usize];
                // A row with a gap looks at its last elements from the end.
                if let Some((l, more)) = self.inside(&fs, rest, rows, fits, |x, f| {
                    Some(if f < x.a as u32 { f } else { n - (x.a + x.b) as u32 + f })
                }) {
                    return Some(join(show(&l), more));
                }
            }
        }
        None
    }
    fn numbers(&mut self, c: Col, rest: &[Col], rows: &[Row], pre: &str) -> Option<Vec<String>> {
        let ty = c.ty;
        let (lo, hi) = match ty {
            t::BOOL => (0, 2),
            t::CHAR => (0, 0x11_0000),
            t::USIZE => (0, INF),
            t::ISIZE => (-INF, INF),
            t::I128 | t::U128 => (i128::MIN, i128::MAX),
            _ => {
                let bits = 8 * self.g.layout(ty).size;
                if is_signed(ty) {
                    (-(1i128 << (bits - 1)), 1 << (bits - 1))
                } else {
                    (0, 1 << bits)
                }
            }
        };
        let (lo, hi): (Pt, Pt) = ((lo, false), (hi, is_wide(ty)));
        let num = |v: i128| {
            if is_signed(ty) || is_wide(ty) {
                order(ty, v)
            } else {
                v as u64 as i128
            }
        };
        let range = |x: &Pn| {
            (
                if x.x & pn::NOLO != 0 { lo } else { (num(x.a), false) },
                if x.x & pn::NOHI != 0 {
                    hi
                } else if x.x & pn::EXCL != 0 {
                    (num(x.b), false)
                } else {
                    after(num(x.b))
                },
            )
        };
        // Surrogates are no characters.
        let mut l: Vec<(Pt, Pt)> = if ty == t::CHAR {
            vec![((0xd800, false), (0xe000, false))]
        } else {
            vec![]
        };
        let lead = self.led && rows.last().unwrap()[0] != NONE;
        l.extend(rows.iter().filter(|r| r[0] != NONE).map(|r| range(&self.n[r[0] as usize])));
        let mut cuts: Vec<Pt> = l.iter().flat_map(|x| [x.0, x.1]).chain([lo, hi]).collect();
        l.sort_unstable();
        let mut at = lo;
        let mut gap = None;
        for x in &l {
            if x.0 > at {
                gap = Some((at, x.0));
                break;
            }
            at = at.max(x.1);
        }
        if gap.is_none() && at < hi {
            gap = Some((at, hi));
        }
        let show = |a: Pt, b: Pt| {
            if is_wide(ty) {
                let one = |v: i128| match v {
                    i128::MIN if ty == t::I128 => "i128::MIN".into(),
                    i128::MAX => format!("{}::MAX", self.g.tyname(ty)),
                    _ if ty == t::U128 => format!("{}_u128", order(ty, v) as u128),
                    _ => format!("{v}_i128"),
                };
                let last = if b.1 { b.0 } else { b.0 - 1 };
                return format!(
                    "{pre}{}",
                    if a.0 == last {
                        one(last)
                    } else if b.1 {
                        format!("{}..", one(a.0))
                    } else {
                        format!("{}..={}", one(a.0), one(last))
                    }
                );
            }
            let (a, b) = (a.0, b.0);
            let one = |v: i128| {
                if ty == t::CHAR {
                    format!("{:?}", char::from_u32(v as u32).unwrap_or('\u{fffd}'))
                } else if ty == t::BOOL {
                    (v == 1).to_string()
                } else {
                    let bits = 8 * self.g.layout(ty).size;
                    let n = self.g.tyname(ty);
                    if v == if is_signed(ty) { -(1i128 << (bits - 1)) } else { -1 } {
                        format!("{n}::MIN")
                    } else if v == (1i128 << (bits - is_signed(ty) as u32)) - 1 {
                        format!("{n}::MAX")
                    } else {
                        format!("{v}_{n}")
                    }
                }
            };
            let last = if a < 0xe000 && b == 0xe000 && ty == t::CHAR {
                0xd7ff
            } else {
                b - 1
            };
            format!(
                "{pre}{}",
                if a == -INF {
                    format!("..{}", one(b))
                } else if b == INF {
                    format!(
                        "{}..",
                        one(
                            if ty == t::USIZE && a > 0 && a > u32::MAX as i128 || ty == t::ISIZE && a > i32::MAX as i128
                            {
                                (1i128 << (8 * self.g.layout(ty).size - is_signed(ty) as u32)) - 1
                            } else {
                                a
                            }
                        )
                    )
                } else if a == last {
                    one(a)
                } else {
                    format!("{}..={}", one(a), one(last))
                }
            )
        };
        if let (Some((a, b)), false) = (gap, lead) {
            let w = show(a, b);
            let l = rows.iter().filter(|r| r[0] == NONE).map(|r| r[1..].to_vec()).collect();
            return Some(join(w, self.find(rest, l)?));
        }
        if rest.is_empty() && !lead {
            return None;
        }
        cuts.sort_unstable();
        cuts.dedup();
        for x in cuts.windows(2) {
            let (a, b) = (x[0], x[1]);
            if ty == t::CHAR && a.0 >= 0xd800 && b.0 <= 0xe000 {
                continue;
            }
            if let Some((_, more)) = self.inside(
                &[],
                rest,
                rows,
                |x| {
                    let r = range(x);
                    r.0 <= a && b <= r.1
                },
                |_, _| None,
            ) {
                return Some(join(show(a, b), more));
            }
        }
        None
    }
}
/// Some values, whichever.
fn any(cols: &[Col]) -> Option<Vec<String>> {
    Some(vec!["_".into(); cols.len()])
}
/// For the lint `unreachable_patterns`. An arm: the `match` it is of, its place, its nodes with their places, and
/// whether it has a guard. If it was read as several, all nodes at the top are rows.
#[derive(Clone)]
pub struct Arm {
    on: u32,
    tk: u32,
    nodes: Vec<Pn>,
    at: Vec<u32>,
    guard: bool,
}
/// The arms of a `match`, or one other pattern; the type; and is there surely a value?
pub struct Arms {
    ty: Ty,
    valid: bool,
    l: Vec<Arm>,
}
impl Fx<'_> {
    /// The nodes from `k0` on are the pattern at `tk` of `on`.
    #[cold]
    pub(super) fn note_arm(&mut self, on: u32, tk: u32, k0: usize, guard: bool) {
        let nodes = self.pn[k0..].to_vec();
        let Some(l) = &mut self.lnt else { return };
        let at = l.at[k0..k0 + nodes.len()].to_vec();
        l.arms.push(Arm { on, tk, nodes, at, guard });
    }
    /// That was all of `on`.
    #[cold]
    pub(super) fn note_arms(&mut self, on: u32, ty: Ty, valid: bool) {
        let Some(l) = &mut self.lnt else { return };
        let n = l.arms.iter().rposition(|a| a.on != on).map_or(0, |i| i + 1);
        let arms = l.arms.split_off(n);
        l.matches.push(Arms { ty, valid, l: arms });
    }
    /// Reports patterns that match nothing that is left for them.
    #[cold]
    pub(super) fn unreached_patterns(&mut self) {
        let Some(mut lnt) = self.lnt.take() else { return };
        for m in std::mem::take(&mut lnt.matches) {
            let ty = self.norm(m.ty, true);
            let cols = [Col { ty, valid: m.valid, top: true }];
            let (mut n, mut rows): (Vec<Pn>, Vec<Row>) = (vec![], vec![]);
            let useful = |n: &[Pn], rows: &[Row], q: u32| {
                let mut rows = rows.to_vec();
                rows.push(vec![q]);
                Cx {
                    g: self.g,
                    nz: None,
                    n,
                    module: self.module,
                    fuel: 1_000_000,
                    tk: m.l[0].tk,
                    led: true,
                }
                .find(&cols, rows)
                .is_some()
            };
            for arm in &m.l {
                let mut i = 0;
                while i < arm.nodes.len() {
                    let len = arm.nodes[i].len as usize;
                    let q = n.len();
                    n.extend(arm.nodes[i..i + len].iter().map(|x| {
                        let mut x = *x;
                        if x.ty != NONE {
                            x.ty = self.norm(x.ty, true);
                        }
                        x
                    }));
                    // rustc says nothing of those that only have values of an empty type.
                    if !useful(&n, &rows, q as u32) {
                        if useful(&n, &[], q as u32) {
                            lnt.dead_pattern(if i == 0 { arm.tk } else { arm.at[i] });
                        }
                    } else if n[q..].iter().any(|x| x.k == pn::OR) {
                        // One of several may be so.
                        let mut each = Each {
                            useful: &useful,
                            n: std::mem::take(&mut n),
                            guard: arm.guard,
                            seen: HashMap::new(),
                            left: 500,
                        };
                        let one = each.n[q..].to_vec();
                        each.look(&one, &(i..i + len).collect::<Vec<_>>(), &rows);
                        n = each.n;
                        if each.left > 0 {
                            for (j, used) in each.seen {
                                if !used {
                                    lnt.dead_pattern(arm.at[j]);
                                }
                            }
                        }
                    }
                    if !arm.guard {
                        rows.push(vec![q as u32]);
                    }
                    i += len;
                }
            }
        }
        self.lnt = Some(lnt);
    }
}
/// Looks at every alternative within one pattern.
struct Each<'a> {
    useful: &'a dyn Fn(&[Pn], &[Row], u32) -> bool,
    n: Vec<Pn>,
    guard: bool,
    /// By the node of an alternative: does it match something, in any place where it is tried?
    seen: HashMap<usize, bool>,
    /// So many more are tried.
    left: u32,
}
impl Each<'_> {
    /// `one` is a pattern, of which each node was node `from[..]` of the arm; `rows` come before it.
    fn look(&mut self, one: &[Pn], from: &[usize], rows: &[Row]) {
        let Some(k) = one.iter().position(|x| x.k == pn::OR) else {
            return;
        };
        let mut rows = rows.to_vec();
        let mut j = k + 1;
        while j < k + one[k].len as usize {
            if self.left == 0 {
                return;
            }
            self.left -= 1;
            let p = self.n.len();
            let end = j + one[j].len as usize;
            let next = picked(one, k, j);
            let places = [&from[..k], &from[j..end], &from[k + one[k].len as usize..]].concat();
            self.n.extend_from_slice(&next);
            let used = (self.useful)(&self.n, &rows, p as u32);
            *self.seen.entry(from[j]).or_insert(false) |= used;
            if used {
                self.look(&next, &places, &rows);
            }
            // A guard may refuse what one binds, and take what the next does.
            if !self.guard {
                rows.push(vec![p as u32]);
            }
            j = end;
        }
    }
}
/// The pattern `n` with its alternative at `j` in place of all those at `k`.
fn picked(n: &[Pn], k: usize, j: usize) -> Vec<Pn> {
    let (all, one) = (n[k].len, n[j].len);
    let mut r = Vec::with_capacity(n.len());
    for (i, x) in n[..k].iter().enumerate() {
        let mut x = *x;
        if i + x.len as usize > k {
            x.len -= all - one;
        }
        r.push(x);
    }
    r.push(Pn { fi: n[k].fi, ..n[j] });
    r.extend(&n[j + 1..j + one as usize]);
    r.extend(&n[k + all as usize..]);
    r
}
fn join(w: String, mut more: Vec<String>) -> Vec<String> {
    more.insert(0, w);
    more
}
fn fields(g: &G, name: String, f: u32, l: &[String]) -> String {
    if l.is_empty() {
        return name;
    }
    format!(
        "{name} {{ {} }}",
        l.iter()
            .enumerate()
            .map(|(i, x)| format!("{}: {x}", g.name(g.fields[f as usize + i].name)))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

//! Lints about patterns: a `let` that is a condition but always matches, ranges that meet in one number, and ranges
//! with one number between them. As those of rustc_pattern_analysis; run only if something asks for one of them.
use super::*;
use crate::lint::l;

/// Rows beyond this many are not compared: each is with each.
const ROWS: usize = 200;

/// A part of a pattern that asks for something: the way to it, by the numbers of fields and variants, and the node.
struct Part {
    path: Vec<u32>,
    node: Pn,
    at: u32,
}
/// One way for a pattern to match, its parts sorted by their paths.
type Way = Vec<Part>;

/// The ways for the pattern at `i` to match, each with the parts of what comes before it.
fn ways(nodes: &[Pn], i: usize, before: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    let x = nodes[i];
    let end = i + x.len as usize;
    let mut j = i + 1;
    match x.k {
        pn::WILD => before,
        pn::OR => {
            let mut all = vec![];
            while j < end && all.len() < ROWS {
                all.extend(ways(nodes, j, before.clone()));
                j += nodes[j].len as usize;
            }
            all
        }
        // What is in a slice is not looked at.
        pn::NUM | pn::SEQ | pn::STR => before
            .into_iter()
            .map(|mut w| {
                w.push(i);
                w
            })
            .collect(),
        _ => {
            let mut all: Vec<Vec<usize>> = if x.k == pn::VAR {
                before
                    .into_iter()
                    .map(|mut w| {
                        w.push(i);
                        w
                    })
                    .collect()
            } else {
                before
            };
            while j < end {
                all = ways(nodes, j, all);
                j += nodes[j].len as usize;
            }
            all
        }
    }
}
/// The path of each node of the pattern that begins at `i`.
fn paths(nodes: &[Pn], i: usize, path: Vec<u32>, all: &mut Vec<Vec<u32>>) {
    let end = i + nodes[i].len as usize;
    all[i] = path.clone();
    let mut j = i + 1;
    while j < end {
        let mut p = path.clone();
        if nodes[i].k != pn::OR {
            p.push(nodes[j].fi);
        }
        paths(nodes, j, p, all);
        j += nodes[j].len as usize;
    }
}
/// The numbers of a range, from the first to the last.
struct Span {
    from: i128,
    to: i128,
}

impl Fx<'_> {
    /// The `let` with the pattern at `pat` is all of a condition, or has an `else`. `all`: its pattern has no parts, so
    /// it matches everything.
    #[cold]
    #[inline(never)]
    pub(in super::super) fn lone_let(&mut self, pat: u32, all: bool) {
        let Some(l) = &mut self.lnt else { return };
        if !l.lets.contains(&(pat, all)) {
            l.lets.push((pat, all));
        }
    }
    /// Looks for all of these lints in the patterns that were noted.
    #[cold]
    pub(in super::super) fn pattern_habits(&mut self) {
        let Some(mut lnt) = self.lnt.take() else { return };
        for (pat, all) in std::mem::take(&mut lnt.lets) {
            if all
                || lnt
                    .matches
                    .iter()
                    .any(|m| m.l.len() == 1 && m.l[0].on == pat && self.takes_all(m))
            {
                self.vain_let(pat);
            }
        }
        if self.g.lint.wants(l::overlapping_range_endpoints) || self.g.lint.wants(l::non_contiguous_range_endpoints) {
            for m in &lnt.matches {
                self.compare_ranges(m);
            }
        }
        self.lnt = Some(lnt);
    }
    /// Does the only pattern of `m` match every value?
    fn takes_all(&self, m: &Arms) -> bool {
        let n: Vec<Pn> = m.l[0]
            .nodes
            .iter()
            .map(|x| {
                let mut x = *x;
                if x.ty != Ty::NONE {
                    x.ty = self.norm(x.ty, true);
                }
                x
            })
            .collect();
        let (mut rows, mut i) = (vec![], 0);
        while i < n.len() {
            rows.push(vec![i as u32]);
            i += n[i].len as usize;
        }
        let cols = [Col { ty: self.norm(m.ty, true), valid: m.valid, top: true }];
        let fuel = 1_000_000;
        guard(|| {
            Cx {
                g: self.g,
                nz: None,
                n: &n,
                module: Some(self.module),
                fuel,
                tk: m.l[0].tk,
                led: false,
            }
            .find(&cols, rows)
        })
        .is_ok_and(|w| w.is_none())
    }
    fn vain_let(&self, pat: u32) {
        let g = self.g;
        let before = g.tok(pat - 2);
        let what = if before == kw(s::WHILE) {
            "irrefutable `while let` pattern"
        } else if before != kw(s::IF) {
            "unreachable `else` clause"
        } else if matches!(g.tok(pat - 3).kind(), k::RP | k::RB | k::IDENT | k::INT | k::STR | k::NTC)
            || g.tok(pat - 3) == kw(s::UNDERSCORE)
        {
            "irrefutable `if let` guard pattern"
        } else {
            "irrefutable `if let` pattern"
        };
        // rustc points to the `else`.
        let at = if what.starts_with("unreachable") {
            (pat..).find(|q| g.tok(*q) == kw(s::ELSE)).unwrap()
        } else {
            pat - 1
        };
        g.lint.note(g, at, l::irrefutable_let_patterns, what.into());
    }
    fn compare_ranges(&self, m: &Arms) {
        let ranged = |x: &Pn| x.k == pn::NUM && (x.x != 0 || x.a != x.b);
        if !m.l.iter().any(|a| a.nodes.iter().any(ranged)) {
            return;
        }
        let mut rows: Vec<Way> = vec![];
        for arm in &m.l {
            let mut path = vec![vec![]; arm.nodes.len()];
            let mut i = 0;
            while i < arm.nodes.len() {
                paths(&arm.nodes, i, vec![], &mut path);
                for w in ways(&arm.nodes, i, vec![vec![]]) {
                    let mut way: Way = w
                        .into_iter()
                        .map(|i| Part { path: path[i].clone(), node: arm.nodes[i], at: self.last_of(arm.at[i]) })
                        .collect();
                    way.sort_by(|a, b| a.path.cmp(&b.path));
                    rows.push(way);
                }
                i += arm.nodes[i].len as usize;
            }
            if rows.len() > ROWS {
                return;
            }
        }
        for i in 0..rows.len() {
            for x in rows[i].iter().filter(|x| ranged(&x.node)) {
                for before in &rows[..i] {
                    self.meets(before, &rows[i], x);
                }
                self.leaves_one(&rows, i, x);
            }
        }
    }
    /// The last token of the pattern behind which `q` is, which a macro may have been given.
    fn last_of(&self, q: u32) -> u32 {
        let mut q = q - 1;
        while matches!(self.g.tok(q).kind(), k::NTC | k::NTO) && q > crate::X0 {
            q -= 1;
        }
        q
    }
    fn span(&self, x: &Pn) -> Option<Span> {
        let ty = self.norm(x.ty, true);
        if ty.is_local() {
            return None;
        }
        let (lo, hi) = self.limits_of(ty)?;
        let num = |v: i128| {
            if is_signed(ty) || is_wide(ty) {
                order(ty, v)
            } else {
                v as u64 as i128
            }
        };
        let from = if x.x & pn::NOLO != 0 { lo } else { num(x.a) };
        let to = if x.x & pn::NOHI != 0 {
            hi
        } else {
            num(x.b) - (x.x & pn::EXCL != 0) as i128
        };
        Some(Span { from, to })
    }
    /// The least and the greatest number of type `ty`.
    fn limits_of(&self, ty: Ty) -> Option<(i128, i128)> {
        if ty == t::CHAR {
            return Some((0, 0x10_ffff));
        }
        if is_wide(ty) {
            return Some((i128::MIN, i128::MAX));
        }
        if !is_int(ty) {
            return None;
        }
        let bits = 8 * self.g.layout(ty).size;
        Some(if is_signed(ty) {
            (-(1i128 << (bits - 1)), (1 << (bits - 1)) - 1)
        } else {
            (0, (1 << bits) - 1)
        })
    }
    /// Can both parts, which are at the same place, match one value?
    fn agree(&self, a: &Pn, b: &Pn) -> bool {
        match (a.k, b.k) {
            (pn::NUM, pn::NUM) => match (self.span(a), self.span(b)) {
                (Some(a), Some(b)) => a.from <= b.to && b.from <= a.to,
                _ => a.a == b.a,
            },
            (pn::VAR, pn::VAR) => a.a == b.a,
            (pn::STR, pn::STR) => a.a == b.a && a.b == b.b,
            _ => false,
        }
    }
    /// May both match one value, by those of their parts that come before `end`? rustc says nothing where each asks for
    /// something that the other does not.
    fn both_match(&self, a: &Way, b: &Way, end: Option<&[u32]>) -> bool {
        let of = |w: &Way, x: &Part| w.iter().find(|y| y.path == x.path).map(|y| y.node);
        let counts = |x: &&Part| end.is_none_or(|e| x.path.as_slice() < e);
        if a.iter()
            .filter(counts)
            .any(|x| of(b, x).is_some_and(|y| !self.agree(&x.node, &y)))
        {
            return false;
        }
        end.is_some() || !(a.iter().any(|x| of(b, x).is_none()) && b.iter().any(|x| of(a, x).is_none()))
    }
    /// Does the range `x` of `row` share only its first or its last number with one of `before`?
    fn meets(&self, before: &Way, row: &Way, x: &Part) {
        let Some(old) = before.iter().find(|y| y.path == x.path && y.node.k == pn::NUM) else {
            return;
        };
        let (Some(a), Some(b)) = (self.span(&old.node), self.span(&x.node)) else {
            return;
        };
        if a.from == a.to
            || b.from == b.to
            || !(a.to == b.from || b.to == a.from)
            || !self.both_match(before, row, None)
        {
            return;
        }
        self.g.lint.note(
            self.g,
            x.at,
            l::overlapping_range_endpoints,
            "multiple patterns overlap on their endpoints".into(),
        );
    }
    /// Does the range `x` of row `i`, `a..b`, leave out `b`, and only that?
    fn leaves_one(&self, rows: &[Way], i: usize, x: &Part) {
        if x.node.x & pn::EXCL == 0 || x.node.x & pn::NOHI != 0 {
            return;
        }
        let ty = self.norm(x.node.ty, true);
        let (Some(me), Some((_, last))) = (self.span(&x.node), self.limits_of(ty)) else {
            return;
        };
        let gap = me.to + 1;
        let others = || {
            rows.iter()
                .filter(|r| self.both_match(&rows[i], r, Some(&x.path)))
                .filter_map(|r| r.iter().find(|y| y.path == x.path))
                .filter_map(|y| self.span(&y.node))
        };
        if others().any(|y| y.from <= gap && gap <= y.to) {
            return;
        }
        let what = if gap == last && !matches!(ty, t::USIZE | t::ISIZE) {
            format!("exclusive range missing `{}::MAX`", self.tn(ty))
        } else if others().any(|y| y.from == gap + 1) {
            "multiple ranges are one apart".into()
        } else {
            return;
        };
        self.g.lint.note(self.g, x.at, l::non_contiguous_range_endpoints, what);
    }
}

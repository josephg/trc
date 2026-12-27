//! `S(a, b)` as a pattern, where the struct or variant has another number of fields.
use super::*;
use crate::fail::{Applicability, Edit, InText, Labelled, Remark};
use crate::marks::Extent;

fn counted(n: usize) -> String {
    format!("{n} field{}", if n == 1 { "" } else { "s" })
}

/// The `(` of the struct or variant of this program whose fields begin at `fields`, and the name before it.
fn definition(g: &G, fields: u32) -> Option<(u32, u32)> {
    for a in (g.base.adts as usize..g.adts.len())
        .map(|i| &g.adts[i])
        .filter(|a| a.tok != 0 && g.mine(a.tok))
    {
        if !a.is_enum() {
            if a.fields == fields && a.nfields != 0 {
                return Some((a.tok, a.tok - 1)).filter(|x| g.tok(x.0).kind() == k::LP);
            }
            continue;
        }
        for i in 0..a.nvariants {
            let v = &g.variants[(a.variants + i) as usize];
            if v.fields == fields && v.nfields != 0 {
                let name = crate::attr::variant_at(g, a, i);
                return Some((name + 1, name)).filter(|x| g.tok(x.0).kind() == k::LP);
            }
        }
    }
    None
}

impl Fx<'_> {
    /// `S(a, b)`, whose `)` is at `end`, where there are `n` fields, from `fields` on.
    #[cold]
    pub(super) fn miscounted_pattern(&self, fields: u32, n: u32, end: u32) -> ! {
        let g = self.g;
        let n = n as usize;
        let open = crate::attr::open_of(g, end);
        let mut given = crate::spans::list(g, open + 1, end);
        given.retain(|part| g.tok(*part) != k::DOT2);
        let start = crate::spans::path_start(g, open - 1);
        let is_variant = n != 0
            && g.all(&g.variants)
                .any(|v| g.variants[v].fields == fields && g.variants[v].nfields != 0);
        let kind = if is_variant { "variant" } else { "struct" };
        let kind = format!("tuple {kind}");
        let msg = format!("this pattern has {}, but the corresponding {kind} has {}", counted(given.len()), counted(n));
        let label = format!("expected {}, found {}", counted(n), given.len());
        let first = given.first().copied().unwrap_or(start);
        let mut e = CompileError::new(first, msg).with_code(23).marking(Extent::Pattern);
        if end >= crate::X0 {
            e.label(label).raise();
        }
        match &given[..] {
            [_, others @ .., last] => {
                e = e.unlabelled();
                let place = |part: &u32, label: String| {
                    let to = g.skip_pat(*part) - 1;
                    InText { start: g.offset(*part), end: g.offset(to) + g.text_len(to), primary: true, label }
                };
                let marked = others.iter().map(|part| place(part, String::new()));
                e.more.get_or_insert_default().in_text = marked.chain([place(last, label)]).collect();
            }
            _ => e = e.label(label),
        }
        if let Some((list, name)) = definition(g, fields) {
            let close = list + g.tok(list).payload();
            let parts = crate::spans::list(g, list + 1, close);
            if g.place(name).0 != g.place(close).0 {
                e = e.beside(name, Extent::Token, format!("{kind} defined here"));
            }
            for (i, part) in parts.iter().enumerate() {
                let to = crate::recover::part_end(g, *part, close);
                let label = if i + 1 == parts.len() {
                    format!("{kind} has {}", counted(n))
                } else {
                    String::new()
                };
                e.more
                    .get_or_insert_default()
                    .beside
                    .push(Labelled { tok: *part, extent: Extent::UpTo(to), label });
            }
        }
        if given.len() < n {
            for (text, way) in ways(g, &given, n, end) {
                let applicability = Applicability::MaybeIncorrect;
                let ways = vec![vec![way]];
                e = e.remark(Remark { level: "help", text: text.into(), ways, applicability, ..Remark::default() });
            }
        }
        e.raise()
    }
}

/// How the pattern that ends at `end` could leave out what it does not name.
fn ways(g: &G, given: &[u32], n: usize, end: u32) -> Vec<(&'static str, Edit)> {
    let missing = n - given.len();
    let more = vec!["_"; missing].join(", ");
    let behind = |with: String| Edit { from: end, to: end, is_behind: false, with };
    let each = if given.is_empty() { more } else { format!(", {more}") };
    let mut ways = vec![("use `_` to explicitly ignore each field", behind(each))];
    let is_wild = |part: &&u32| g.tok(**part) == kw(s::UNDERSCORE);
    if given.iter().all(|part| is_wild(&part)) {
        let from = given.first().copied().unwrap_or(end);
        let all = Edit { from, to: end, is_behind: false, with: "..".into() };
        ways.push(("use `..` to ignore all fields", all));
    } else if missing > 1 {
        let tail = given.iter().position(|part| is_wild(&part)).map_or(end, |i| given[i] - 1);
        let rest = Edit { from: tail, to: end, is_behind: false, with: ", ..".into() };
        ways.push(("use `..` to ignore the rest of the fields", rest));
    }
    ways
}

//! What may come behind a fragment in a rule: a later Rust may let the fragment be longer, so rustc allows only a few
//! tokens there.
use super::*;

/// What a step expects next.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    /// A token, or an open bracket, which is only its kind.
    Token(u32),
    Fragment(Fragment, VarId),
}

/// The fragments that this is about: of the others it is always known where they end.
pub(super) fn is_open_ended(kind: Fragment) -> bool {
    use Fragment::*;
    matches!(kind, Expr | Expr2021 | Stmt | Pat | PatParam | Path | Ty | Vis)
}

/// May `next` come behind a fragment of this kind?
fn is_allowed(kind: Fragment, next: Next) -> bool {
    let (token, fragment) = match next {
        Next::Token(t) => (Some(t), None),
        Next::Fragment(kind, _) => (None, Some(kind)),
    };
    let token_is = |ok: fn(u32) -> bool| token.is_some_and(ok);
    match kind {
        Fragment::Expr | Fragment::Expr2021 | Fragment::Stmt => {
            token_is(|t| matches!(t, k::FATARROW | k::COMMA | k::SEMI))
        }
        Fragment::Pat | Fragment::PatParam => {
            token_is(|t| matches!(t, k::FATARROW | k::COMMA | k::EQ) || t == kw(s::IF) || t == kw(s::IN))
                || token == Some(k::OR) && kind == Fragment::PatParam
        }
        Fragment::Path | Fragment::Ty => {
            fragment == Some(Fragment::Block)
                || token_is(|t| {
                    let signs = [
                        k::LC,
                        k::LB,
                        k::FATARROW,
                        k::COMMA,
                        k::GT,
                        k::SHR,
                        k::EQ,
                        k::COLON,
                        k::SEMI,
                        k::OR,
                        kw(s::AS),
                        kw(s::WHERE),
                    ];
                    signs.contains(&t)
                })
        }
        _ => {
            matches!(fragment, Some(Fragment::Ident | Fragment::Ty | Fragment::Path))
                || token_is(|t| {
                    t == k::COMMA || matches!(t.kind(), k::IDENT | k::KW) && t != kw(s::PRIV) || begins_type(t)
                })
        }
    }
}

/// The same in the words of rustc.
fn allowed(kind: Fragment) -> &'static str {
    match kind {
        Fragment::Expr | Fragment::Expr2021 | Fragment::Stmt => "`=>`, `,` or `;`",
        Fragment::PatParam => "`=>`, `,`, `=`, `|`, `if`, `if let` or `in`",
        Fragment::Pat => "`=>`, `,`, `=`, `if`, `if let` or `in`",
        Fragment::Vis => "`,`, an ident or a type",
        _ => "`{`, `[`, `=>`, `,`, `>`, `=`, `:`, `;`, `|`, `as` or `where`",
    }
}

impl Rule {
    /// The steps that may come at `step`. Like rustc, forgets that what a repetition without separator repeats may
    /// follow itself.
    fn next_steps(&self, step: u32, found: &mut Vec<u32>) {
        if found.contains(&step) {
            return;
        }
        found.push(step);
        match self.takes[step as usize] {
            Take::Repeat { behind, is_optional, .. } => {
                self.next_steps(step + 1, found);
                if is_optional {
                    self.next_steps(behind, found);
                }
            }
            Take::Again { .. } => self.next_steps(step + 1, found),
            Take::Separator(_) => self.next_steps(step + 2, found),
            _ => {}
        }
    }
    /// Checks what follows each fragment of the matcher that opens at `open`.
    pub(super) fn check_behind(&self, g: &G, open: u32) {
        let mut wrong: Vec<CompileError> = vec![];
        for (i, take) in self.takes.iter().enumerate() {
            let Take::Fragment(kind, variable) = *take else {
                continue;
            };
            if !is_open_ended(kind) {
                continue;
            }
            let mut steps = vec![];
            self.next_steps(i as u32 + 1, &mut steps);
            let next = |step: &u32| match self.takes[*step as usize] {
                Take::Token(t) | Take::Name { name: t, .. } | Take::Separator(t) | Take::Open(t) => {
                    Some(Next::Token(t))
                }
                Take::Fragment(kind, variable) => Some(Next::Fragment(kind, variable)),
                _ => None,
            };
            let all: Vec<Next> = steps.iter().filter_map(next).collect();
            for next in &all {
                let ends = matches!(next, Next::Token(t) if closes(*t));
                if !ends && !is_allowed(kind, *next) {
                    wrong.push(self.wrong_behind(g, open, variable, *next, all.len() == 1));
                }
            }
        }
        if let Some(mut first) = wrong.first().cloned() {
            first.more.get_or_insert_default().next = wrong.split_off(1);
            first.raise();
        }
    }
    /// A variable of the matcher at `open` may not have `next` behind it. `is_sure`: nothing else can come there.
    #[cold]
    fn wrong_behind(&self, g: &G, open: u32, variable: VarId, next: Next, is_sure: bool) -> CompileError {
        let close = open + g.tok(open).payload();
        let Variable { name, kind, .. } = self[variable];
        let n = g.frag_name(kind);
        let of_name = |name: u32| {
            (open + 1..close)
                .find(|p| g.tok(*p) == odd::DOLLAR && norm(g.tok(p + 1)).payload() == name)
                .unwrap_or(open)
        };
        let (what, at, extent) = match next {
            Next::Fragment(kind, other) => {
                let other = self[other].name;
                let at = of_name(other);
                (format!("`${}:{}`", g.name(other), g.frag_name(kind)), at, Extent::UpTo(at + 4))
            }
            Next::Token(t) => {
                let from = of_name(name) + 4;
                let at = (from..close).find(|p| g.glued(*p, norm(g.tok(*p))).is == t).unwrap_or(from);
                (format!("`{}`", g.tok_text(t)), at, Extent::Token)
            }
        };
        let verb = if is_sure { "is" } else { "may be" };
        let msg =
            format!("`${}:{n}` {verb} followed by {what}, which is not allowed for `{n}` fragments", g.name(name));
        let mut e = CompileError::new(at, msg)
            .marking(extent)
            .label(format!("not allowed after `{n}` fragments"))
            .note(format!("allowed there are: {}", allowed(kind)));
        let has_param = g.edition_of(open) != "2018" && g.edition_of(open) != "2015";
        if kind == Fragment::Pat && next == Next::Token(k::OR) && has_param {
            let from = of_name(name);
            let how = format!("help: try a `pat_param` fragment specifier instead: `${}:pat_param`", g.name(name));
            e = e.beside(from, Extent::UpTo(from + 4), how);
        }
        e
    }
}

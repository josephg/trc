//! What may come behind a fragment in a rule: a later Rust may let the fragment be longer, so rustc allows only a few
//! tokens there.
use super::*;

impl Def_<'_> {
    /// The steps that may come at `i`. Like rustc, forgets that what a repetition without separator repeats may follow
    /// itself.
    fn next(&self, i: u32, l: &mut Vec<u32>) {
        if l.contains(&i) {
            return;
        }
        l.push(i);
        match self.arm.ops[i as usize] {
            Op::Seq { end, opt, .. } => {
                self.next(i + 1, l);
                if opt {
                    self.next(end, l);
                }
            }
            Op::Again { .. } => self.next(i + 1, l),
            Op::Sep(_) => self.next(i + 2, l),
            _ => {}
        }
    }
    /// Checks what follows each fragment: a later Rust may let it be longer.
    pub(super) fn check_follow(&self, q: u32) {
        let mut wrong: Vec<CompileError> = vec![];
        for (i, op) in self.arm.ops.iter().enumerate() {
            let Op::Frag(kind, v) = *op else { continue };
            if !matches!(kind, fr::EXPR | fr::EXPR21 | fr::STMT | fr::PAT | fr::PATP | fr::PATH | fr::TY | fr::VIS) {
                continue;
            }
            let mut l = vec![];
            self.next(i as u32 + 1, &mut l);
            let is_step = |j: &&u32| {
                matches!(
                    self.arm.ops[**j as usize],
                    Op::Tok(_) | Op::Name(..) | Op::Sep(_) | Op::Open(_) | Op::Frag(..)
                )
            };
            let is_sure = l.iter().filter(is_step).count() == 1;
            for j in l {
                let (t, f) = match self.arm.ops[j as usize] {
                    Op::Tok(t) | Op::Name(t, _) | Op::Sep(t) => (t, NONE),
                    Op::Open(t) => (t, NONE),
                    Op::Frag(f, _) => (0, f),
                    _ => continue,
                };
                if closes(t) {
                    continue;
                }
                let ok = match kind {
                    fr::EXPR | fr::EXPR21 | fr::STMT => matches!(t, k::FATARROW | k::COMMA | k::SEMI),
                    fr::PAT | fr::PATP => {
                        matches!(t, k::FATARROW | k::COMMA | k::EQ)
                            || t == kw(s::IF)
                            || t == kw(s::IN)
                            || t == k::OR && kind == fr::PATP
                    }
                    fr::PATH | fr::TY => {
                        f == fr::BLOCK
                            || matches!(
                                t,
                                k::LC
                                    | k::LB
                                    | k::FATARROW
                                    | k::COMMA
                                    | k::GT
                                    | k::SHR
                                    | k::EQ
                                    | k::COLON
                                    | k::SEMI
                                    | k::OR
                            )
                            || t == kw(s::AS)
                            || t == kw(s::WHERE)
                    }
                    _ => {
                        matches!(f, fr::IDENT | fr::TY | fr::PATH)
                            || f == NONE
                                && (t == k::COMMA
                                    || matches!(t.kind(), k::IDENT | k::KW) && t != kw(s::PRIV)
                                    || begins_type(t))
                    }
                };
                if !ok {
                    let next = if f == NONE { Ok(t) } else { Err((self.next_var(j), f)) };
                    wrong.push(self.wrong_follow(q, (self.arm.vars[v as usize].sym, kind), next, is_sure));
                }
            }
        }
        if let Some(mut first) = wrong.first().cloned() {
            first.more.get_or_insert_default().next = wrong.split_off(1);
            first.raise();
        }
    }
    /// Fragment `(name, kind)` of the matcher at `open` may not have `next` behind it: a token, or another fragment.
    #[cold]
    fn wrong_follow(
        &self,
        open: u32,
        (name, kind): (u32, u32),
        next: Result<u32, (u32, u32)>,
        is_sure: bool,
    ) -> CompileError {
        let g = self.g;
        let close = open + g.tok(open).payload();
        let n = g.frag_name(kind);
        let of_name = |name: u32| {
            (open + 1..close)
                .find(|p| g.tok(*p) == odd::DOLLAR && norm(g.tok(p + 1)) >> 6 == name)
                .unwrap_or(open)
        };
        let (what, at, extent) = match next {
            Err((other, f)) => {
                let at = of_name(other);
                (format!("`${}:{}`", g.name(other), g.frag_name(f)), at, Extent::UpTo(at + 4))
            }
            Ok(t) => {
                let from = of_name(name) + 4;
                let at = (from..close).find(|p| g.glued(*p, norm(g.tok(*p))).is == t).unwrap_or(from);
                (format!("`{}`", g.tok_text(t)), at, Extent::Token)
            }
        };
        let allowed = match kind {
            fr::EXPR | fr::EXPR21 | fr::STMT => "`=>`, `,` or `;`",
            fr::PATP => "`=>`, `,`, `=`, `|`, `if`, `if let` or `in`",
            fr::PAT => "`=>`, `,`, `=`, `if`, `if let` or `in`",
            fr::VIS => "`,`, an ident or a type",
            _ => "`{`, `[`, `=>`, `,`, `>`, `=`, `:`, `;`, `|`, `as` or `where`",
        };
        let verb = if is_sure { "is" } else { "may be" };
        let msg =
            format!("`${}:{n}` {verb} followed by {what}, which is not allowed for `{n}` fragments", g.name(name));
        let mut e = CompileError::new(at, msg)
            .marking(extent)
            .label(format!("not allowed after `{n}` fragments"))
            .note(format!("allowed there are: {allowed}"));
        if kind == fr::PAT && next == Ok(k::OR) && g.edition_of(open) != "2018" && g.edition_of(open) != "2015" {
            let from = of_name(name);
            let how = format!("help: try a `pat_param` fragment specifier instead: `${}:pat_param`", g.name(name));
            e = e.beside(from, Extent::UpTo(from + 4), how);
        }
        e
    }
    fn next_var(&self, j: u32) -> u32 {
        let Op::Frag(_, v) = self.arm.ops[j as usize] else {
            unreachable!()
        };
        self.arm.vars[v as usize].sym
    }
}

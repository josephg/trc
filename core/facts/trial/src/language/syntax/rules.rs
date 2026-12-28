//! `macro_rules!`: matching and writing out, tokens to tokens. Fragments are found by where they end, not by a full
//! grammar; a repetition takes all it can get.
use super::{lex::*, outline::*, parse::P};

enum Pat {
    Tok(Token),
    Group(u8, Vec<Pat>),
    Var(Sym, Sym),
    Rep(Vec<Pat>, Option<Token>, u8),
}
enum Bound {
    One(Range),
    Many(Vec<Binds>),
}
type Binds = Vec<(Sym, Bound)>;

fn same(a: &Token, b: &Token) -> bool {
    a.t == b.t && a.ch == b.ch && (!a.has_sym() || a.val == b.val)
}
/// `$( .. ) sep op` at `i` (after the `$`): the separator, the operator, and the place after.
fn repeat(t: &[Token], i: usize) -> (Option<Token>, u8, usize) {
    let j = i + t[i].val as usize + 1;
    let op = |k: usize| t.get(k).filter(|t| t.is(b'*') || t.is(b'+') || t.is(b'?')).map(|t| t.ch);
    if let Some(o) = op(j)
        && !(op(j + 1).is_some() && !t[j].is(b'?') && t[j].joint)
    {
        return (None, o, j + 1);
    }
    match op(j + 1) {
        Some(o) => (t.get(j).copied(), o, j + 2),
        None => (None, b'*', j + 1),
    }
}
fn patterns(t: &[Token]) -> Vec<Pat> {
    let (mut out, mut i) = (vec![], 0);
    while i < t.len() {
        if t[i].is(b'$') && i + 1 < t.len() {
            if t[i + 1].open(b'(') {
                let (sep, op, next) = repeat(t, i + 1);
                out.push(Pat::Rep(patterns(&t[i + 2..i + 1 + t[i + 1].val as usize]), sep, op));
                i = next;
                continue;
            }
            if let (Some(n), true, Some(k)) =
                (t[i + 1].sym(), t.get(i + 2).is_some_and(|t| t.is(b':')), t.get(i + 3).and_then(|t| t.sym()))
            {
                out.push(Pat::Var(n, k));
                i += 4;
                continue;
            }
        }
        if t[i].t == T::Open {
            let e = i + t[i].val as usize;
            out.push(Pat::Group(t[i].ch, patterns(&t[i + 1..e])));
            i = e + 1
        } else {
            out.push(Pat::Tok(t[i]));
            i += 1
        }
    }
    out
}
/// The end of a fragment that begins at `i`, or `None`.
fn fragment(kind: Sym, t: &[Token], i: usize) -> Option<usize> {
    let none = kind == kw::VIS;
    let Some(tok) = t.get(i) else { return none.then_some(i) };
    let mut p = P { t, i };
    let skip_to = |stop: &dyn Fn(usize) -> bool| {
        let mut p = P { t, i };
        while !p.done() && !stop(p.i) {
            p.skip()
        }
        (p.i > i).then_some(p.i)
    };
    let arrow = |j: usize| t[j].is(b'=') && t[j].joint && t.get(j + 1).is_some_and(|t| t.is(b'>'));
    match kind {
        kw::IDENT => (tok.t == T::Ident && !tok.kw(kw::UNDERSCORE)).then_some(i + 1),
        kw::LIFETIME => (tok.t == T::Lifetime).then_some(i + 1),
        kw::LITERAL => {
            let j = if tok.is(b'-') { i + 1 } else { i };
            t.get(j)
                .filter(|t| matches!(t.t, T::Num | T::Str | T::Char) || t.kw(kw::TRUE) || t.kw(kw::FALSE))
                .map(|_| j + 1)
        }
        kw::TT => {
            if tok.t == T::Open {
                return Some(i + tok.val as usize + 1);
            }
            if tok.t == T::Close {
                return None;
            }
            // operators of several characters are one token to a macro
            let ch = |k: usize| t.get(k).filter(|t| t.t == T::Punct).map_or(0, |t| t.ch);
            let two = tok.t == T::Punct && tok.joint;
            let three = two && t.get(i + 1).is_some_and(|t| t.joint);
            if three
                && matches!(
                    (tok.ch, ch(i + 1), ch(i + 2)),
                    (b'<', b'<', b'=') | (b'>', b'>', b'=') | (b'.', b'.', b'=' | b'.')
                )
            {
                return Some(i + 3);
            }
            if two
                && matches!(
                    (tok.ch, ch(i + 1)),
                    (b'=', b'=' | b'>')
                        | (b':', b':')
                        | (b'-', b'>')
                        | (b'&', b'&')
                        | (b'|', b'|')
                        | (b'<', b'<')
                        | (b'>', b'>')
                        | (b'.', b'.')
                        | (b'+' | b'-' | b'*' | b'/' | b'%' | b'^' | b'!' | b'&' | b'|' | b'<' | b'>', b'=')
                )
            {
                return Some(i + 2);
            }
            Some(i + 1)
        }
        kw::VIS => {
            if !tok.kw(kw::PUB) {
                return Some(i);
            }
            let paren = t.get(i + 1).is_some_and(|t| t.open(b'('))
                && t.get(i + 2)
                    .is_some_and(|t| [kw::CRATE, kw::SUPER, kw::SELF, kw::IN].iter().any(|k| t.kw(*k)));
            Some(if paren { i + 2 + t[i + 1].val as usize } else { i + 1 })
        }
        kw::BLOCK => tok.open(b'{').then(|| i + tok.val as usize + 1),
        kw::PATH => {
            p.path(true)?;
            Some(p.i)
        }
        kw::TY => {
            if tok.t == T::Close
                || matches!(tok.t, T::Num | T::Str | T::Char)
                || tok.t == T::Punct && !matches!(tok.ch, b'&' | b'*' | b'<' | b':' | b'!' | b'?')
            {
                return None;
            }
            p.ty();
            (p.i > i).then_some(p.i.min(t.len()))
        }
        kw::META => {
            p.path(false)?;
            if p.t.get(p.i).is_some_and(|t| t.t == T::Open) {
                p.skip()
            } else if p.is(b'=') {
                let mut q = P { t, i: p.i };
                while !q.done() && !q.is(b',') {
                    q.skip()
                }
                p.i = q.i
            }
            Some(p.i)
        }
        kw::PAT | kw::PAT_PARAM => skip_to(&|j| t[j].is(b',') || t[j].is(b'=') || t[j].kw(kw::IF) || t[j].kw(kw::IN)),
        kw::STMT => skip_to(&|j| t[j].is(b';')),
        kw::ITEM => {
            let (mut v, mut l) = (t.to_vec(), vec![]);
            let first = outline(&mut v, &mut l, (i as u32, t.len() as u32), &Cfg(Set::default(), true))
                .into_iter()
                .next()?;
            (first.kind != Kind::Bad).then_some(first.whole.1 as usize)
        }
        _ => {
            // an expression
            let mut p = P { t, i };
            if t[i].is(b'|') {
                p.i += 1;
                while !p.done() && !p.is(b'|') {
                    p.skip()
                }
                p.i += 1
            }
            while !p.done() && !(p.is(b',') || p.is(b';') || arrow(p.i)) {
                if p.is(b':')
                    && t.get(p.i + 1).is_some_and(|t| t.is(b':'))
                    && t.get(p.i + 2).is_some_and(|t| t.is(b'<'))
                {
                    p.i += 2;
                    let mut d = 0;
                    while !p.done() {
                        if p.is(b'<') {
                            d += 1
                        }
                        if p.is(b'>') {
                            d -= 1
                        }
                        p.skip();
                        if d == 0 {
                            break;
                        }
                    }
                } else {
                    p.skip()
                }
            }
            (p.i > i).then_some(p.i.min(t.len()))
        }
    }
}
fn matches(pats: &[Pat], t: &[Token], mut i: usize, out: &mut Binds) -> Option<usize> {
    for p in pats {
        match p {
            Pat::Tok(x) => {
                if !t.get(i).is_some_and(|y| same(x, y)) {
                    return None;
                }
                i += 1
            }
            Pat::Group(c, inner) => {
                if !t.get(i).is_some_and(|y| y.open(*c)) {
                    return None;
                }
                let e = i + t[i].val as usize;
                if matches(inner, &t[..e], i + 1, out)? != e {
                    return None;
                }
                i = e + 1;
            }
            Pat::Var(n, kind) => {
                let e = fragment(*kind, t, i)?;
                out.push((*n, Bound::One((i as u32, e as u32))));
                i = e
            }
            Pat::Rep(inner, sep, op) => {
                let mut rounds = vec![];
                loop {
                    let from = match sep {
                        Some(s) if !rounds.is_empty() => {
                            if !t.get(i).is_some_and(|y| same(s, y)) {
                                break;
                            }
                            i + 1
                        }
                        _ => i,
                    };
                    let mut b = vec![];
                    match matches(inner, t, from, &mut b) {
                        Some(e) if e > i => {
                            i = e;
                            rounds.push(b)
                        }
                        _ => break,
                    }
                    if *op == b'?' {
                        break;
                    }
                }
                if *op == b'+' && rounds.is_empty() {
                    return None;
                }
                // names are known also when there was no round
                let mut names = vec![];
                vars(inner, &mut names);
                for (k, n) in names.into_iter().enumerate() {
                    out.push((
                        n,
                        Bound::Many(
                            rounds
                                .iter_mut()
                                .map(|b| {
                                    if k < b.len() {
                                        vec![(n, std::mem::replace(&mut b[k].1, Bound::One((0, 0))))]
                                    } else {
                                        vec![]
                                    }
                                })
                                .collect(),
                        ),
                    ))
                }
            }
        }
    }
    Some(i)
}
fn vars(p: &[Pat], out: &mut Vec<Sym>) {
    for p in p {
        match p {
            Pat::Var(n, _) => out.push(*n),
            Pat::Group(_, v) | Pat::Rep(v, ..) => vars(v, out),
            Pat::Tok(_) => {}
        }
    }
}

struct Writer<'a> {
    args: &'a [Token],
    krate: Sym,
    out: Vec<Token>,
    left: usize,
}
impl Writer<'_> {
    fn write(&mut self, t: &[Token], b: &[&Binds]) -> Option<()> {
        let find = |n: Sym| b.iter().rev().find_map(|b| b.iter().find(|x| x.0 == n).map(|x| &x.1));
        let mut i = 0;
        while i < t.len() {
            self.left = self.left.checked_sub(1)?;
            if t[i].is(b'$') && i + 1 < t.len() {
                if t[i + 1].kw(kw::CRATE) {
                    self.out.push(Token { ch: b'$', ..Token::ident(self.krate) });
                    i += 2;
                    continue;
                }
                if let Some(n) = t[i + 1].sym()
                    && let Some(x) = find(n)
                {
                    let Bound::One(r) = x else { return None };
                    self.left = self.left.checked_sub((r.1 - r.0) as usize)?;
                    self.out.extend_from_slice(&self.args[r.0 as usize..r.1 as usize]);
                    i += 2;
                    continue;
                }
                if t[i + 1].open(b'(') {
                    let inner = &t[i + 2..i + 1 + t[i + 1].val as usize];
                    let (sep, _, next) = repeat(t, i + 1);
                    let rounds: Vec<&Vec<Binds>> = inner
                        .windows(2)
                        .filter(|w| w[0].is(b'$'))
                        .filter_map(|w| w[1].sym())
                        .filter_map(|n| match find(n) {
                            Some(Bound::Many(m)) => Some(m),
                            _ => None,
                        })
                        .collect();
                    let n = rounds.iter().map(|m| m.len()).max()?;
                    if rounds.iter().any(|m| m.len() != n) {
                        return None;
                    }
                    for k in 0..n {
                        if k > 0
                            && let Some(s) = sep
                        {
                            self.out.push(s)
                        }
                        let mut b2 = b.to_vec();
                        b2.extend(rounds.iter().map(|m| &m[k]));
                        self.write(inner, &b2)?;
                    }
                    i = next;
                    continue;
                }
            }
            self.out.push(t[i]);
            i += 1;
        }
        Some(())
    }
}
/// What `args` become by the first rule that fits. `None`: no rule fits, or it cannot be written out.
pub fn expand(def: &[Token], args: &[Token], krate: Sym) -> Option<Vec<Token>> {
    let mut i = 0;
    while i < def.len() {
        if def[i].t != T::Open {
            return None;
        }
        let e = i + def[i].val as usize;
        let j = e + 3; // after `=>`
        if !(def.get(e + 1)?.is(b'=') && def.get(e + 2)?.is(b'>') && def.get(j)?.t == T::Open) {
            return None;
        }
        let z = j + def[j].val as usize;
        let mut b = vec![];
        if matches(&patterns(&def[i + 1..e]), args, 0, &mut b) == Some(args.len()) {
            let mut w = Writer { args, krate, out: vec![], left: 2_000_000 };
            w.write(&def[j + 1..z], &[&b])?;
            return pair(&mut w.out).then_some(w.out);
        }
        i = z + 1;
        if def.get(i).is_some_and(|t| t.is(b';')) {
            i += 1
        }
    }
    None
}

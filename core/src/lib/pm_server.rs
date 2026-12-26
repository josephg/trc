// rustc's side of `proc_macro::bridge`, for the real `proc_macro`: a page of conversions, `ours` (lib/proc_macro.rs)
// does everything else. In crates of macros (lib/pm_main.rs) and in tools/macrohost.rs.
use ours::{Run, TokenStream as Ts, TokenTree as Tt};
use proc_macro::bridge::{self, client::Client, server, DelimSpan, Diagnostic, ExpnGlobals, LitKind, TokenTree};
use std::ops::{Bound, Range};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Sp(u32);
impl From<ours::Span> for Sp {
    fn from(s: ours::Span) -> Sp {
        Sp(s.0)
    }
}
impl Sp {
    fn o(self) -> ours::Span {
        ours::Span(self.0)
    }
}
struct Host {
    saved: Vec<Sp>,
}
type Tree = TokenTree<Ts, Sp, u32>;
type Lit = bridge::Literal<Sp, u32>;

/// The kind of a literal, its text without quotes and the like, its suffix.
fn split(t: &str) -> (LitKind, &str, &str) {
    let b = t.as_bytes();
    let q = b
        .iter()
        .position(|c| matches!(c, b'"' | b'\''))
        .filter(|i| b[..*i].iter().all(|c| c.is_ascii_alphabetic() || *c == b'#'));
    if let Some(q) = q {
        let n = b[..q].iter().filter(|c| **c == b'#').count();
        let raw = b[..q].contains(&b'r');
        let end = b.iter().rposition(|c| *c == b[q]).unwrap();
        let k = match (b[0], raw, b[q]) {
            (b'b', true, _) => LitKind::ByteStrRaw(n as u8),
            (b'b', _, b'"') => LitKind::ByteStr,
            (b'b', ..) => LitKind::Byte,
            (b'c', true, _) => LitKind::CStrRaw(n as u8),
            (b'c', ..) => LitKind::CStr,
            (_, true, _) => LitKind::StrRaw(n as u8),
            (_, _, b'"') => LitKind::Str,
            _ => LitKind::Char,
        };
        return (k, &t[q + 1..end], &t[end + 1 + n..]);
    }
    let s = b.starts_with(b"-") as usize;
    let run = |mut i: usize, f: fn(&u8) -> bool| {
        while b.get(i).is_some_and(|c| *c == b'_' || f(c)) {
            i += 1;
        }
        i
    };
    let mut k = LitKind::Integer;
    let e = match b.get(s + 1).filter(|_| b[s] == b'0') {
        Some(b'x') => run(s + 2, u8::is_ascii_hexdigit),
        Some(b'b' | b'o') => run(s + 2, u8::is_ascii_digit),
        _ => {
            let mut e = run(s, u8::is_ascii_digit);
            if b.get(e) == Some(&b'.') {
                k = LitKind::Float;
                e = run(e + 1, u8::is_ascii_digit);
            }
            if matches!(b.get(e), Some(b'e' | b'E')) {
                let d = e + 1 + matches!(b.get(e + 1), Some(b'+' | b'-')) as usize;
                let x = run(d, u8::is_ascii_digit);
                if b[d..x].iter().any(u8::is_ascii_digit) {
                    k = LitKind::Float;
                    e = x;
                }
            }
            e
        }
    };
    (k, &t[..e], &t[e..])
}
fn lit(l: &ours::Literal) -> Lit {
    let t = ours::text(l.t);
    let (kind, s, x) = split(&t);
    Lit {
        kind,
        symbol: ours::number(s),
        suffix: (!x.is_empty()).then(|| ours::number(x)),
        span: l.s.into(),
    }
}
fn theirs(t: Tt) -> Tree {
    match t {
        Tt::Group(g) => {
            let (open, close, entire) = (g.open.into(), g.close.into(), g.span().into());
            TokenTree::Group(bridge::Group {
                delimiter: match g.d {
                    ours::Delimiter::Parenthesis => proc_macro::Delimiter::Parenthesis,
                    ours::Delimiter::Brace => proc_macro::Delimiter::Brace,
                    ours::Delimiter::Bracket => proc_macro::Delimiter::Bracket,
                    ours::Delimiter::None => proc_macro::Delimiter::None,
                },
                stream: (!g.s.is_empty()).then_some(g.s),
                span: DelimSpan { open, close, entire },
            })
        }
        Tt::Ident(i) => TokenTree::Ident(bridge::Ident {
            sym: i.t,
            kind: if i.raw {
                bridge::IdentKind::Raw
            } else {
                bridge::IdentKind::Normal
            },
            span: i.s.into(),
        }),
        Tt::Punct(p) => TokenTree::Punct(bridge::Punct {
            ch: p.as_char() as u8,
            joint: p.spacing() == ours::Spacing::Joint,
            span: p.span().into(),
        }),
        Tt::Literal(l) => TokenTree::Literal(lit(&l)),
    }
}
fn back(t: Tree) -> Tt {
    match t {
        TokenTree::Group(g) => Tt::Group(ours::Group {
            d: match g.delimiter {
                proc_macro::Delimiter::Parenthesis => ours::Delimiter::Parenthesis,
                proc_macro::Delimiter::Brace => ours::Delimiter::Brace,
                proc_macro::Delimiter::Bracket => ours::Delimiter::Bracket,
                proc_macro::Delimiter::None => ours::Delimiter::None,
            },
            s: g.stream.unwrap_or_default(),
            open: g.span.open.o(),
            close: g.span.close.o(),
        }),
        TokenTree::Ident(i) => {
            Tt::Ident(ours::Ident { t: i.sym, raw: i.kind == bridge::IdentKind::Raw, s: i.span.o() })
        }
        TokenTree::Punct(p) => {
            let mut r = ours::Punct::new(
                p.ch as char,
                if p.joint {
                    ours::Spacing::Joint
                } else {
                    ours::Spacing::Alone
                },
            );
            r.set_span(p.span.o());
            Tt::Punct(r)
        }
        TokenTree::Literal(l) => {
            let (s, x) = (ours::text(l.symbol), l.suffix.map(ours::text).unwrap_or_default());
            let raw = |p: &str, n: u8| {
                let h = "#".repeat(n as usize);
                format!("{p}r{h}\"{s}\"{h}{x}")
            };
            let t = match l.kind {
                LitKind::Byte => format!("b'{s}'{x}"),
                LitKind::Char => format!("'{s}'{x}"),
                LitKind::Str => format!("\"{s}\"{x}"),
                LitKind::ByteStr => format!("b\"{s}\"{x}"),
                LitKind::CStr => format!("c\"{s}\"{x}"),
                LitKind::StrRaw(n) => raw("", n),
                LitKind::ByteStrRaw(n) => raw("b", n),
                LitKind::CStrRaw(n) => raw("c", n),
                LitKind::Integer | LitKind::Float | LitKind::ErrWithGuar => format!("{s}{x}"),
            };
            Tt::Literal(ours::Literal { t: ours::number(&t), s: l.span.o() })
        }
    }
}
impl server::Server for Host {
    type TokenStream = Ts;
    type Span = Sp;
    type Symbol = u32;
    fn globals(&mut self) -> ExpnGlobals<Sp> {
        ExpnGlobals {
            def_site: ours::Span::def_site().into(),
            call_site: ours::Span::call_site().into(),
            mixed_site: ours::Span::mixed_site().into(),
        }
    }
    fn intern_symbol(t: &str) -> u32 {
        ours::number(t)
    }
    fn with_symbol_string(s: &u32, f: impl FnOnce(&str)) {
        f(&ours::text(*s))
    }
    fn track_env_var(&mut self, _: &str, _: Option<&str>) {}
    fn track_path(&mut self, _: &str) {}
    fn literal_from_str(&mut self, s: &str) -> Result<Lit, String> {
        s.parse::<ours::Literal>().map(|l| lit(&l)).map_err(|e| e.to_string())
    }
    fn emit_diagnostic(&mut self, d: Diagnostic<Sp>) {
        if matches!(d.level, proc_macro::Level::Error) {
            panic!("{}", d.message)
        }
        eprintln!("{}", d.message);
    }
    fn ts_drop(&mut self, _: Ts) {}
    fn ts_clone(&mut self, s: &Ts) -> Ts {
        s.clone()
    }
    fn ts_is_empty(&mut self, s: &Ts) -> bool {
        s.is_empty()
    }
    fn ts_expand_expr(&mut self, _: &Ts) -> Result<Ts, ()> {
        Err(())
    }
    fn ts_from_str(&mut self, s: &str) -> Result<Ts, String> {
        s.parse::<Ts>().map_err(|e| e.to_string())
    }
    fn ts_to_string(&mut self, s: &Ts) -> String {
        s.to_string()
    }
    fn ts_from_token_tree(&mut self, t: Tree) -> Ts {
        back(t).into()
    }
    fn ts_concat_trees(&mut self, b: Option<Ts>, l: Vec<Tree>) -> Ts {
        let mut r = b.unwrap_or_default();
        r.extend(l.into_iter().map(back));
        r
    }
    fn ts_concat_streams(&mut self, b: Option<Ts>, l: Vec<Ts>) -> Ts {
        let mut r = b.unwrap_or_default();
        r.extend(l);
        r
    }
    fn ts_into_trees(&mut self, s: Ts) -> Vec<Tree> {
        s.into_iter().map(theirs).collect()
    }
    fn span_debug(&mut self, s: Sp) -> String {
        format!("{:?}", s.o())
    }
    fn span_parent(&mut self, _: Sp) -> Option<Sp> {
        None
    }
    fn span_source(&mut self, s: Sp) -> Sp {
        s
    }
    fn span_byte_range(&mut self, s: Sp) -> Range<usize> {
        s.o().byte_range()
    }
    fn span_start(&mut self, s: Sp) -> Sp {
        s.o().start().into()
    }
    fn span_end(&mut self, s: Sp) -> Sp {
        s.o().end().into()
    }
    fn span_line(&mut self, s: Sp) -> usize {
        s.o().line()
    }
    fn span_column(&mut self, s: Sp) -> usize {
        s.o().column()
    }
    fn span_file(&mut self, s: Sp) -> String {
        s.o().file()
    }
    fn span_local_file(&mut self, s: Sp) -> Option<String> {
        s.o().local_file().map(|p| p.to_string_lossy().into_owned())
    }
    fn span_join(&mut self, a: Sp, b: Sp) -> Option<Sp> {
        a.o().join(b.o()).map(Sp::from)
    }
    fn span_subspan(&mut self, _: Sp, _: Bound<usize>, _: Bound<usize>) -> Option<Sp> {
        None
    }
    fn span_resolved_at(&mut self, s: Sp, a: Sp) -> Sp {
        s.o().resolved_at(a.o()).into()
    }
    fn span_source_text(&mut self, s: Sp) -> Option<String> {
        s.o().source_text()
    }
    fn span_save_span(&mut self, s: Sp) -> usize {
        self.saved.push(s);
        self.saved.len() - 1
    }
    fn span_recover_proc_macro_span(&mut self, _: usize) -> Sp {
        ours::Span::mixed_site().into()
    }
    fn symbol_normalize_and_validate_ident(&mut self, t: &str) -> Result<u32, ()> {
        let mut c = t.chars();
        if c.next().is_some_and(|c| c == '_' || c.is_alphabetic())
            && c.all(|c| c == '_' || c.is_alphanumeric() || !c.is_ascii())
        {
            Ok(ours::number(t))
        } else {
            Err(())
        }
    }
}
fn call(k: u8, c: Client) -> Run {
    Run::Any(Box::new(move |a, b| {
        let h = Host { saved: vec![] };
        let r = if k == 1 {
            c.run2(&server::SAME_THREAD, h, a, b, false)
        } else {
            c.run1(&server::SAME_THREAD, h, b, false)
        };
        r.unwrap_or_else(|e| match e.into_string() {
            Some(t) => panic!("{t}"),
            None => std::panic::panic_any(()),
        })
    }))
}

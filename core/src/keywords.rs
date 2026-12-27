//! A name that was meant to be a keyword: `whilee a < b`.
use crate::distance::best_match;
use crate::fail::Remark;
use crate::glob::*;
use crate::lex::{k, Token};
use crate::similar::replaced_for_sure;

const ALWAYS: [&str; 35] = [
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in",
    "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super",
    "trait", "true", "type", "unsafe", "use", "where", "while",
];
const SINCE_2018: [&str; 3] = ["async", "await", "dyn"];

/// The keyword at `tok`, of which `msg` says that it is written in the wrong case.
fn in_lowercase(g: &G, msg: &str, tok: u32) -> Option<Remark> {
    let keyword = msg.strip_prefix("keyword `")?.strip_suffix("` is written in the wrong case")?;
    let is_it = g.name(g.original(tok).payload()).eq_ignore_ascii_case(keyword);
    is_it.then(|| replaced_for_sure("write it in lowercase", tok, keyword))
}

/// `msg` says that at `tok` one of several other things was expected. rustc looks at the token there, if a keyword
/// could be there, and else at the one before.
#[cold]
pub fn misspelled(g: &G, msg: &str, tok: u32) -> Option<Remark> {
    let Some(listed) = msg.strip_prefix("expected one of ") else {
        return in_lowercase(g, msg, tok);
    };
    let is_name = |tok: u32| g.original(tok).kind() == k::IDENT;
    if !is_name(tok) && g.original(tok).kind() != k::KW {
        return None;
    }
    let expected: Vec<&str> = listed.split(", found ").next()?.split('`').skip(1).step_by(2).collect();
    let expected: Vec<&str> = expected.into_iter().filter(|word| ALWAYS.contains(word)).collect();
    let of_expected = || is_name(tok).then(|| similar(g, tok, &expected)).flatten();
    let of_all = || {
        let since = g.edition_of(tok);
        let mut all = ALWAYS.to_vec();
        all.extend(SINCE_2018.iter().filter(|_| since >= "2018"));
        all.extend(["gen"].iter().filter(|_| since >= "2024"));
        is_name(tok - 1).then(|| similar(g, tok - 1, &all)).flatten()
    };
    of_expected().or_else(of_all)
}

fn similar(g: &G, tok: u32, keywords: &[&str]) -> Option<Remark> {
    let name = g.name(g.original(tok).payload());
    let lowercase = name.to_lowercase();
    if keywords.contains(&&lowercase[..]) {
        return Some(replaced_for_sure(&format!("write keyword `{lowercase}` in lowercase"), tok, &lowercase));
    }
    let keyword = best_match(keywords, name, None)?;
    Some(replaced_for_sure(&format!("there is a keyword `{keyword}` with a similar name"), tok, keyword))
}

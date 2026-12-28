//! Edits of real sources, as somebody would type them: of one line, somewhere in the text.
use crate::{language::front::Disk, random::Rng, steps::Change};
use std::sync::Arc;

pub const KINDS: &[&str] = &[
    "a line before all",
    "in a body",
    "a call in a body that finds nothing",
    "a new function",
    "a name that hides a glob's",
    "a parameter",
    "a new implementation",
    "a field",
    "a rule in a macro",
    "a use",
    "a method in a trait",
    "a constant",
];
/// A place for an edit of this kind, or nothing. Works on lines, like somebody who types.
pub fn edit(d: &Disk, files: &[Arc<str>], kind: usize, k: usize, r: &mut Rng) -> Option<Change> {
    for _ in 0..400 {
        let f = &files[r.n(files.len())];
        let text = &d.files[f];
        let v: Vec<&str> = text.lines().collect();
        if v.is_empty() {
            continue;
        }
        let i = r.n(v.len());
        // the first line after a random one that fits
        let find = |p: &dyn Fn(&str) -> bool| v.iter().enumerate().skip(i).take(300).find(|l| p(l.1)).map(|l| l.0);
        let strip = |l: &str| {
            let l = l.trim_start();
            let l = l.strip_prefix("pub(crate) ").or(l.strip_prefix("pub ")).unwrap_or(l);
            l.to_string()
        };
        let is_fn = |l: &str| strip(l).starts_with("fn ") && l.trim_end().ends_with('{') && l.contains('(');
        let after = |i: usize, s: String| {
            let mut o: Vec<&str> = v[..=i].to_vec();
            o.push(&s);
            o.extend(&v[i + 1..]);
            o.join("\n") + "\n"
        };
        let end = |s: String| format!("{text}\n{s}\n");
        let new = match kind {
            0 => format!("// {k}\n{text}"),
            1 => after(find(&is_fn)?, format!("let _lab = {k};")),
            2 => after(find(&is_fn)?, format!("nothing{k}::at_all();")),
            3 => end(format!("fn lab_{k}() {{}}")),
            4 => {
                if !v
                    .iter()
                    .map(|l| l.trim())
                    .any(|l| (l.starts_with("use ") || l.starts_with("pub use ")) && l.ends_with("::*;"))
                {
                    continue;
                }
                let Some(w) = v
                    .iter()
                    .flat_map(|l| l.split(|c: char| !c.is_alphanumeric() && c != '_'))
                    .filter(|w| {
                        w.len() > 3
                            && w.starts_with(|c: char| c.is_uppercase())
                            && !text.contains(&format!("struct {w}"))
                            && !text.contains(&format!("enum {w}"))
                    })
                    .nth(r.n(5))
                else {
                    continue;
                };
                end(format!("struct {w};"))
            }
            5 => {
                let Some(i) = find(&is_fn) else { continue };
                let mut o: Vec<String> = v.iter().map(|l| l.to_string()).collect();
                o[i] = o[i].replacen('(', &format!("(lab_{k}: u8, "), 1);
                o.join("\n") + "\n"
            }
            6 => {
                let Some(i) = find(&|l| strip(l).starts_with("trait ")) else {
                    continue;
                };
                if v[i].starts_with(' ') {
                    continue;
                }
                let n: String = strip(v[i])[6..]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                end(format!("struct Lab{k}; impl {n} for Lab{k} {{}}"))
            }
            7 => {
                let Some(i) = find(&|l| strip(l).starts_with("struct ") && l.ends_with('{')) else {
                    continue;
                };
                after(i, format!("lab_{k}: u8,"))
            }
            8 => {
                let Some(i) = find(&|l| l.trim_start().starts_with("macro_rules! ") && l.ends_with('{')) else {
                    continue;
                };
                after(i, format!("(lab_never {k}) => {{}};"))
            }
            9 => end(format!("use std::fmt as lab_{k};")),
            10 => {
                let Some(i) = find(&|l| strip(l).starts_with("trait ") && l.ends_with('{')) else {
                    continue;
                };
                after(i, format!("fn lab_{k}(&self) {{}}"))
            }
            _ => {
                let Some(i) = find(&|l| strip(l).starts_with("const ") && l.contains(": usize = ") && l.ends_with(';'))
                else {
                    continue;
                };
                let mut o: Vec<String> = v.iter().map(|l| l.to_string()).collect();
                o[i] = o[i].replace(';', &format!(" + {};", k % 7 + 1));
                o.join("\n") + "\n"
            }
        };
        return Some(Change::File(f.clone(), Some(new.into())));
    }
    None
}
pub fn sources(d: &Disk) -> Vec<Arc<str>> {
    d.files
        .keys()
        .filter(|f| f.ends_with(".rs") && (f.contains("/src/") || f.starts_with("src/")))
        .cloned()
        .collect()
}

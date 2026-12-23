//! `--prints`: `derive(Debug)` and formatting macros, put into a finished program of profile `real` at the rates of real crates: 4.3 derives and 2.5 macros
//! per 1000 code lines. All else stays as it is without the option, so the difference of two times is what they cost.
//!
//! Measured are the two rates. Assumed is the mix: of the macros half are `write!` in an impl of `Display`, three in ten `println!`, two in ten `eprintln!`;
//! two in three of what they print are numbers and strings with `{}`, the rest `{:?}`.

use crate::rng::Rng;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

const DERIVES: f64 = 0.0043;
const MACROS: f64 = 0.0025;
const SIMPLE: &[&str] = &["u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize", "u128", "i128", "bool", "char", "f32", "f64", "&'static str"];

struct Def<'a> { /** Line of the `#[derive(..)]`. */ at: usize, end: usize, name: &'a str, generic: bool, fields: Vec<(&'a str, &'a str)>, uses: Vec<&'a str> }

fn words(s: &str) -> impl Iterator<Item = &str> { s.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase())) }
/// The name that a line defines a type of.
fn named(l: &str) -> Option<&str> { let l = l.trim_start(); let l = l.strip_prefix("pub(crate) ").or(l.strip_prefix("pub ")).unwrap_or(l); let r = l.strip_prefix("struct ").or(l.strip_prefix("enum ")).or(l.strip_prefix("type "))?; r.split(|c: char| !c.is_alphanumeric() && c != '_').next() }

pub fn add(text: &str, seed: u64) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let code = lines.iter().filter(|l| { let l = l.trim(); !l.is_empty() && !l.starts_with("//") }).count() as f64;
    let mut r = Rng::new(seed ^ 0x7072696e7473);
    let mut defs = vec![];
    for (at, l) in lines.iter().enumerate() {
        if !l.trim_start().starts_with("#[derive(") { continue; }
        let Some(name) = named(lines[at + 1]) else { continue };
        let pad = l.len() - l.trim_start().len();
        let mut end = at + 1;
        if !lines[end].ends_with(['}', ';']) { while !(lines[end].trim_start() == "}" && lines[end].len() == pad + 1) { end += 1; } }
        let head = lines[at + 1].trim_start();
        let is_struct = head.contains("struct ");
        let fields = lines[at + 1..end].iter().skip(1).filter(|_| is_struct).filter_map(|l| { let l = l.trim(); let l = l.strip_prefix("pub(crate) ").or(l.strip_prefix("pub ")).unwrap_or(l); if l.starts_with('/') { return None; } l.strip_suffix(',')?.split_once(": ") }).collect();
        let uses = lines[at + 1..=end].iter().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| words(l)).filter(|w| *w != name).collect();
        defs.push(Def { at, end, name, generic: head.contains('<'), fields, uses });
    }
    // Modules may have types of the same name: all of them then.
    let mut of: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, d) in defs.iter().enumerate() { of.entry(d.name).or_default().push(i); }
    // Types that cannot have it, as they own something; and names for others, which is easier.
    let derived: HashSet<usize> = defs.iter().map(|d| d.at + 1).collect();
    let not: HashSet<&str> = lines.iter().enumerate().filter(|(i, _)| !derived.contains(i)).filter_map(|(_, l)| named(l)).collect();
    let mut has = vec![false; defs.len()];
    let want = (code * DERIVES) as usize;
    let mut n = 0;
    for _ in 0..20 * defs.len() {
        if n >= want { break; }
        // It and all that it holds.
        let (mut l, mut i) = (vec![r.below(defs.len())], 0);
        while i < l.len() { for u in &defs[l[i]].uses { for j in of.get(u).into_iter().flatten() { if !l.contains(j) { l.push(*j); } } } i += 1; }
        if l.iter().any(|i| not.contains(defs[*i].name) || defs[*i].uses.iter().any(|u| not.contains(u))) { continue; }
        for i in l { n += !has[i] as usize; has[i] = true; }
    }
    let able: Vec<usize> = (0..defs.len()).filter(|i| has[*i] && !defs[*i].generic).collect();
    let mut items: HashMap<usize, String> = HashMap::new();
    let mut shown = HashSet::new();
    for k in 0..(code * MACROS) as usize {
        let i = able[r.below(able.len())];
        let d = &defs[i];
        let pad = " ".repeat(lines[d.at].len() - lines[d.at].trim_start().len());
        let kind = r.below(10);
        let display = kind < 5 && shown.insert(i);
        let me = if display { "self" } else { "x" };
        let mut f: Vec<(String, bool)> = d.fields.iter().map(|(n, t)| (format!("{me}.{n}"), SIMPLE.contains(t))).filter(|_| r.below(3) != 0).take(4).collect();
        if f.is_empty() { f.push((if display { "&self" } else { "x" }.into(), false)); }
        if display { f.retain(|x| x.0 != "&self"); }
        let mut s = format!("{} ", d.name.to_lowercase());
        for (j, (_, simple)) in f.iter().enumerate() { let _ = write!(s, "{}{}{}", if j == 0 { "" } else { ", " }, ["", "at ", "len=", "of "][r.below(4)], if *simple { "{}" } else { "{:?}" }); }
        let args: String = f.iter().map(|x| format!(", {}", x.0)).collect();
        let out = items.entry(d.end).or_default();
        let _ = if display { writeln!(out, "\n{pad}impl core::fmt::Display for {} {{\n{pad}    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {{\n{pad}        write!(f, \"{s}\"{args})\n{pad}    }}\n{pad}}}", d.name) }
            else { writeln!(out, "\n{pad}pub(crate) fn report_{k}(x: &{}, count: u32) {{\n{pad}    if count > 1 {{\n{pad}        {}!(\"{s} ({{count}})\"{args});\n{pad}    }}\n{pad}}}", d.name, if kind < 8 { "println" } else { "eprintln" }) };
    }
    let at: HashSet<usize> = (0..defs.len()).filter(|i| has[*i]).map(|i| defs[i].at).collect();
    let mut out = String::with_capacity(text.len() * 21 / 20);
    for (i, l) in lines.iter().enumerate() {
        if at.contains(&i) { out.push_str(&l.replacen("(Clone, Copy", "(Clone, Copy, Debug", 1)); } else { out.push_str(l); }
        out.push('\n');
        if let Some(s) = items.get(&i) { out.push_str(s); }
    }
    out
}

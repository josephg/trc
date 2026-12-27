//! The lint `unexpected_cfgs`: names and values in a `cfg` that nobody expects, by the options `--check-cfg` and by
//! what rustc knows itself. Without such an option all is expected, as in rustc, and nothing is done; cargo always
//! gives some.
use crate::lex::Token;
use crate::{
    glob::G,
    lex::{str_bytes, NKW, PRE},
    lint::l,
};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Mutex, OnceLock,
    },
};

/// What rustc knows, written by tools/knowncfgs.py: names, each with its values; `-`: without a value; `""`: the empty
/// one.
const KNOWN: &str = include_str!("lib/cfgs.txt");

/// What a name may be: with anything, or with these values, `None` being without one.
enum Values {
    Any,
    These(HashSet<Option<String>>),
}
#[derive(Default)]
pub struct Expected {
    names: HashMap<String, Values>,
    /// Are names that are not among them expected too?
    any: bool,
}
/// Set if there is something to check.
pub static EXPECTED: OnceLock<Expected> = OnceLock::new();

/// Of one crate: pairs of a name and a value that were found to be expected, and where others have been told of.
#[derive(Default)]
pub struct Seen {
    good: [[AtomicU64; 2]; 32],
    told: Mutex<HashSet<u32>>,
}

/// One piece of the value of an option.
#[derive(Clone, PartialEq, Debug)]
enum Piece {
    Name(String),
    Text(String),
    Mark(char),
}

impl Expected {
    /// From the values of all options `--check-cfg`. The error is for one that is wrong.
    pub fn new(options: &[&str]) -> Result<Expected, String> {
        let mut r = Expected::default();
        for o in options {
            if r.option(o).is_none() {
                return Err(format!("invalid `--check-cfg` argument: `{o}`"));
            }
        }
        for line in KNOWN.lines() {
            let mut words = line.split(' ');
            let name = words.next().unwrap_or_default();
            r.add(
                name,
                Values::These(
                    words
                        .map(|w| match w {
                            "-" => None,
                            "\"\"" => Some(String::new()),
                            _ => Some(w.into()),
                        })
                        .collect(),
                ),
            );
        }
        Ok(r)
    }
    fn add(&mut self, name: &str, values: Values) {
        match (self.names.get_mut(name), values) {
            (Some(Values::Any), _) => {}
            (Some(Values::These(old)), Values::These(new)) => old.extend(new),
            (_, values) => {
                self.names.insert(name.into(), values);
            }
        }
    }
    /// `cfg(name, .., values("a", "b", none()))`, `cfg(name, values(any()))` or `cfg(any())`.
    fn option(&mut self, o: &str) -> Option<()> {
        let pieces = pieces(o)?;
        let args = list(&pieces, "cfg")?;
        let (mut names, mut values): (Vec<String>, Option<Values>) = (vec![], None);
        for a in &args {
            match a {
                [Piece::Name(n)] if values.is_none() && !["self", "Self", "super", "crate", "_"].contains(&&n[..]) => {
                    names.push(n.clone())
                }
                _ if list(a, "any").is_some_and(|l| l.is_empty()) && args.len() == 1 => {
                    self.any = true;
                    return Some(());
                }
                _ if !names.is_empty() && values.is_none() => values = Some(self::values(&list(a, "values")?)?),
                _ => return None,
            }
        }
        for n in &names {
            self.add(
                n,
                match &values {
                    None => Values::These([None].into()),
                    Some(Values::Any) => Values::Any,
                    Some(Values::These(l)) => Values::These(l.clone()),
                },
            );
        }
        Some(())
    }
}
fn values(l: &[&[Piece]]) -> Option<Values> {
    let empty = |a: &[Piece], n: &str| list(a, n).is_some_and(|l| l.is_empty());
    if let [one] = l {
        if empty(one, "any") {
            return Some(Values::Any);
        }
    }
    l.iter()
        .map(|a| match a {
            [Piece::Text(t)] => Some(Some(t.clone())),
            _ if empty(a, "none") => Some(None),
            _ => None,
        })
        .collect::<Option<_>>()
        .map(Values::These)
}
/// What is between the commas of `name(..)`.
fn list<'a>(p: &'a [Piece], name: &str) -> Option<Vec<&'a [Piece]>> {
    let [Piece::Name(n), Piece::Mark('('), inner @ .., Piece::Mark(')')] = p else {
        return None;
    };
    if n != name {
        return None;
    }
    let (mut l, mut from, mut depth) = (vec![], 0, 0);
    for (i, x) in inner.iter().enumerate() {
        match x {
            Piece::Mark('(') => depth += 1,
            Piece::Mark(')') => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            Piece::Mark(',') if depth == 0 => {
                l.push(&inner[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    if from < inner.len() {
        l.push(&inner[from..]);
    }
    (depth == 0 && l.iter().all(|x| !x.is_empty())).then_some(l)
}
fn pieces(o: &str) -> Option<Vec<Piece>> {
    let (mut l, mut rest) = (vec![], o.trim_start());
    let word = |c: char| c == '_' || c.is_alphanumeric();
    while let Some(c) = rest.chars().next() {
        let n = match c {
            '(' | ')' | ',' => {
                l.push(Piece::Mark(c));
                1
            }
            '"' => {
                let mut end = 1;
                loop {
                    match rest.as_bytes().get(end)? {
                        b'"' => break,
                        b'\\' => end += 2,
                        _ => end += 1,
                    }
                }
                // The literal is read to its end only.
                l.push(Piece::Text(String::from_utf8(str_bytes(&rest.as_bytes()[..end + 1], 0)).ok()?));
                end + 1
            }
            _ if word(c) && !c.is_numeric() => {
                let raw = if rest.starts_with("r#") { 2 } else { 0 };
                let n = rest[raw..].find(|c| !word(c)).unwrap_or(rest.len() - raw);
                let name = &rest[raw..raw + n];
                // A keyword has to be raw, but for those that are none in edition 2015.
                if n == 0
                    || raw == 0
                        && PRE[..NKW as usize].contains(&name)
                        && !matches!(name, "async" | "await" | "dyn" | "try")
                {
                    return None;
                }
                l.push(Piece::Name(name.into()));
                raw + n
            }
            _ => return None,
        };
        rest = rest[n..].trim_start();
    }
    Some(l)
}

impl G {
    /// The name at `q` in a `cfg` is asked for with the literal `v`, or with none if that is 0.
    #[inline]
    pub fn expects(&self, q: u32, v: u32) {
        let Some(x) = EXPECTED.get() else { return };
        let pair = (self.tok(q).payload() as u64) << 32 | v as u64;
        let at = &self.cfg.seen.good[(pair.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 59) as usize];
        if at[0].load(Relaxed) != pair && at[1].load(Relaxed) != pair {
            self.look_up(x, q, v, pair, at);
        }
    }
    #[cold]
    #[inline(never)]
    fn look_up(&self, x: &Expected, q: u32, v: u32, pair: u64, at: &[AtomicU64; 2]) {
        let name = self.name(self.tok(q).payload());
        let value = (v != 0).then(|| String::from_utf8_lossy(&str_bytes(self.lit(v), 0)).into_owned());
        let what = match x.names.get(name) {
            None if x.any => None,
            // As it has to be written.
            None => Some(format!(
                "name: `{}`",
                if matches!(name, "async" | "await" | "dyn" | "try") && self.edition_of(q) < "2018" {
                    name.into()
                } else {
                    self.raw(self.tok(q).payload())
                }
            )),
            Some(Values::Any) => None,
            Some(Values::These(l)) if l.contains(&value) => None,
            Some(_) => Some(match value {
                Some(v) => format!("value: `{}`", v),
                None => "value: (none)".into(),
            }),
        };
        let Some(what) = what else {
            at[(at[0].load(Relaxed) != 0) as usize].store(pair, Relaxed);
            return;
        };
        // The same attribute is met several times.
        if self.cfg.seen.told.lock().unwrap().insert(q) {
            self.lint
                .note(self, q, l::unexpected_cfgs, format!("unexpected `cfg` condition {what}"));
        }
    }
}

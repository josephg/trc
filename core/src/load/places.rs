//! From tokens to files, lines and columns.
use super::{Cut, File, ENV, LINES, TEXT, UNSET};
use crate::glob::*;
use std::sync::atomic::Ordering::*;

fn newlines(s: &[u8]) -> u32 {
    s.chunks(128)
        .map(|s| s.iter().map(|c| (*c == b'\n') as u8).sum::<u8>() as u32)
        .sum()
}

/// A rule for make: the program and all files it was made from.
pub fn dep_info(g: &G, out: &str) -> String {
    let all = g.files.list();
    let mut l: Vec<String> = all
        .iter()
        .map(|f| f.path.strip_prefix(TEXT).unwrap_or(&f.path))
        .filter(|p| !p.starts_with('<'))
        .map(|p| p.replace(' ', "\\ "))
        .collect();
    let mut seen = std::collections::HashSet::new();
    l.retain(|p| seen.insert(p.clone()));
    let mut env: Vec<String> = all
        .iter()
        .filter_map(|f| {
            if let Some(n) = f.path.strip_prefix(ENV) {
                Some(format!(
                    "# env-dep:{n}={}\n",
                    String::from_utf8_lossy(&g.src[f.s..f.e])
                        .replace('\\', "\\\\")
                        .replace('\n', "\\n")
                        .replace('\r', "\\r")
                ))
            } else {
                f.path.strip_prefix(UNSET).map(|n| format!("# env-dep:{n}\n"))
            }
        })
        .collect();
    env.sort();
    if !env.is_empty() {
        env.insert(0, "\n".into());
    }
    format!(
        "{}: {}\n\n{}{}",
        out.replace(' ', "\\ "),
        l.join(" "),
        l.iter().map(|f| format!("{f}:\n")).collect::<String>(),
        env.concat()
    )
}

impl G {
    /// The stretch of source with the token at `q`, if it has any.
    pub fn cut(&self, q: u32) -> Option<&'static Cut> {
        let has = |c: &&'static Cut| q - c.base <= c.n;
        if let Some(c) = self.files.last(q, false).filter(has) {
            return Some(c);
        }
        self.files
            .late
            .lock()
            .unwrap()
            .iter()
            .copied()
            .filter(|c| c.base <= q)
            .find(has)
    }
    /// For sorting by place in the source: the order in which files were read, and so of tokens in different ones, is
    /// not always the same.
    pub fn order(&self, q: u32) -> (u32, &'static str, u32) {
        match self.cut(q) {
            None => (if q == NONE { NONE } else { 0 }, "", q),
            Some(c) => {
                let r = c.file.rank.load(Relaxed);
                (r, if r == u32::MAX { &c.file.path } else { "" }, q - if r == u32::MAX { c.base } else { 0 })
            }
        }
    }
    /// Line of offset `o` in `c`, and where that begins.
    pub fn line_in(&self, c: &'static Cut, o: usize) -> (u32, usize) {
        let lines = |c: &'static Cut| c.lines.get_or_init(|| crate::lex::ends(&self.src, c.s, c.e));
        let first = *c.line.get_or_init(|| {
            // The cuts of a file are next to each other.
            match self.files.last(c.base, true) {
                Some(b) if std::ptr::eq(b.file, c.file) && b.e == c.s => {
                    self.line_in(b, b.s).0 + lines(b).last().unwrap()
                }
                _ => 1 + newlines(&self.src[c.file.s..c.s]),
            }
        });
        let i = (o - c.s) / LINES;
        let (b, n) = crate::lex::line_at(&self.src, c.file.s, c.s + i * LINES, o);
        (first + lines(c)[i] + n, b)
    }
    /// Line and column at offset `o` of `file`.
    pub fn line(&self, file: &File, o: usize) -> (usize, usize) {
        // The number of newlines before each block.
        const B: usize = 4096;
        let t = &self.src[file.s..file.e];
        let mut o = (o - file.s).min(t.len());
        // The end of the file is not on a line of its own behind the last newline, but one further on the last line.
        let behind = o == t.len() && t.last() == Some(&b'\n');
        o -= behind as usize;
        let l = file.lines.get_or_init(|| {
            let mut n = 0;
            t.chunks(B)
                .chain([&[][..]])
                .map(|s| {
                    let m = n;
                    n += newlines(s);
                    m
                })
                .collect()
        });
        let a = t[..o].iter().rposition(|c| *c == b'\n').map_or(0, |a| a + 1);
        (
            1 + (l[o / B] + newlines(&t[o / B * B..o])) as usize,
            String::from_utf8_lossy(&t[a..o]).chars().count() + 1 + behind as usize,
        )
    }
}

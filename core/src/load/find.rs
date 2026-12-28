//! Which file a module is in, and its text.
use super::{File, Room, DEEP, PAD};
use crate::{glob::*, lex};
use std::path::Path;

/// Without a BOM, and where the tokens start: after a first line `#!..`, unless that is an attribute.
pub(super) fn head(g: &G, s: usize, e: usize) -> (usize, usize) {
    let t = &g.src[..e + PAD];
    let s = s + 3 * t[s..].starts_with(b"\xef\xbb\xbf") as usize;
    if !t[s..].starts_with(b"#!") || t[behind_blanks(t, s + 2, e)] == b'[' {
        return (s, s);
    }
    (s, t[s..e].iter().position(|c| *c == b'\n').map_or(e, |n| s + n))
}
/// The next place from `p` on that is no blank and in no comment. One that documents something is a token.
fn behind_blanks(t: &[u8], mut p: usize, e: usize) -> usize {
    loop {
        let documents = matches!(&t[p..p + 3], b"//!" | b"/*!")
            || matches!(&t[p..p + 3], b"///" | b"/**") && !matches!(t[p + 3], b'/' | b'*');
        if t[p].is_ascii_whitespace() {
            p += 1;
        } else if documents {
            return p;
        } else if t[p..].starts_with(b"//") {
            while p < e && t[p] != b'\n' {
                p += 1;
            }
        } else if t[p..].starts_with(b"/*") {
            p = behind_comment(t, p, e);
        } else {
            return p;
        }
    }
}
/// The end of the comment at `p`, in which there may be others.
fn behind_comment(t: &[u8], mut p: usize, e: usize) -> usize {
    let mut depth = 0;
    while p < e {
        match &t[p..p + 2] {
            b"/*" => {
                depth += 1;
                p += 2;
            }
            b"*/" => {
                depth -= 1;
                p += 2;
                if depth == 0 {
                    break;
                }
            }
            _ => p += 1,
        }
    }
    p
}
pub(super) fn sym_text(g: &G, x: u32) -> String {
    String::from_utf8_lossy(&lex::str_bytes(g.lit(x), 0)).into()
}

pub(super) fn join(dir: &str, x: &str) -> String {
    Path::new(dir).join(x).to_string_lossy().into()
}

pub(super) fn dir_of(path: &str) -> String {
    Path::new(path).parent().map_or(String::new(), |p| p.to_string_lossy().into())
}

/// Where the files of a module are: in the directory `.0`, or below it in one with the name `.1` if that is not 0 (that
/// of a module in `x.rs`).
pub(super) type Place = (String, u32);

pub(super) const IN_BLOCK: &str = "cannot declare a file module inside a block unless it has a path attribute";

/// The same for a module `name {..}` in such a one. `path`: symbol of its `#[path]`, or `NONE`.
pub(super) fn inner_dir(g: &G, (dir, rel): Place, name: u32, path: u32) -> Place {
    if path != NONE {
        return (join(&dir, &sym_text(g, path)), 0);
    }
    let dir = if rel != 0 { join(&dir, g.name(rel)) } else { dir };
    (join(&dir, g.name(name)), 0)
}

/// Where text comes from: the file system, or an image (`G::given`).
pub(super) enum From {
    File(std::fs::File),
    Text(&'static [u8]),
}

impl From {
    pub fn open(g: &G, p: &str) -> std::io::Result<From> {
        match &g.given {
            None => match crate::realstd::patched(p) {
                None => std::fs::File::open(crate::project::real(g.env, p)).map(From::File),
                Some(t) => t.map(From::Text),
            },
            Some(l) => l.get(p).map(|t| From::Text(t)).ok_or(std::io::ErrorKind::NotFound.into()),
        }
    }
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        use std::io::Read;
        match self {
            From::File(f) => f.read(b),
            From::Text(t) => t.read(b),
        }
    }
    fn len(&self) -> usize {
        match self {
            From::File(f) => f.metadata().map_or(0, |m| m.len() as usize),
            From::Text(t) => t.len(),
        }
    }
}

/// A file to read: that of the module `name`, declared at `tok` in `up`.
pub(super) struct Task {
    pub id: usize,
    pub tok: u32,
    pub name: u32,
    pub path: u32,
    pub at: Place,
    pub up: &'static File,
}

/// Opens the file of a module. Also returns the path, and its `rel`.
fn open(g: &G, t: &Task) -> (From, String, u32) {
    let miss = |p: &str, e: std::io::Error| -> ! { fail(t.tok, format!("couldn't read `{p}`: {e}")) };
    if t.path != NONE {
        let p = join(&t.at.0, &sym_text(g, t.path));
        return match From::open(g, &p) {
            Ok(f) => (f, p, 0),
            Err(e) => miss(&p, e),
        };
    }
    let dir = if t.at.1 != 0 {
        join(&t.at.0, g.name(t.at.1))
    } else {
        t.at.0.clone()
    };
    let name = g.name(t.name);
    let (a, b) = (join(&dir, &format!("{name}.rs")), join(&dir, &format!("{name}/mod.rs")));
    match From::open(g, &a) {
        Ok(f) => {
            if g.given.is_none() && crate::project::real(g.env, &b).exists() {
                fail(t.tok, format!("file for module `{name}` found at both \"{a}\" and \"{b}\""));
            }
            g.files.absent.lock().unwrap().push(b);
            (f, a, t.name)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match From::open(g, &b) {
            Ok(f) => {
                g.files.absent.lock().unwrap().push(a);
                (f, b, 0)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fail(t.tok, format!("file not found for module `{name}`: neither \"{a}\" nor \"{b}\""))
            }
            Err(e) => miss(&b, e),
        },
        Err(e) => miss(&a, e),
    }
}

/// The file at `path` is among those around `t`.
#[cold]
fn circular(t: &Task, path: &str) -> ! {
    let mut way = vec![path.to_string()];
    let mut u = Some(t.up);
    while let Some(x) = u {
        way.push(x.path.to_string());
        if Path::new(&x.path) == Path::new(path) {
            break;
        }
        u = x.up;
    }
    way.reverse();
    fail(t.tok, format!("circular modules: {}", way.join(" -> ")))
}

/// Reads the file of a module into `room`. Also returns where its tokens start.
pub(super) fn read(g: &G, t: &Task, room: &mut Room) -> (&'static File, usize) {
    let (mut f, path, rel) = open(g, t);
    let mut u = Some(t.up);
    while let Some(x) = u {
        if Path::new(&x.path) == Path::new(&path) {
            circular(t, &path);
        }
        u = x.up;
    }
    if t.up.deep >= DEEP {
        fail(t.tok, "modules in files are nested too deeply");
    }
    let (at, e) = fill(g, &mut f, room).unwrap_or_else(|e| fail(t.tok, format!("couldn't read `{path}`: {e}")));
    let (s, p) = head(g, at, e);
    let dir = dir_of(&path);
    let file = File {
        dir,
        rel,
        up: Some(t.up),
        deep: t.up.deep + 1,
        at: t.tok,
        ..File::old(path.leak(), s, e, u32::MAX)
    };
    (Box::leak(Box::new(file)), p)
}

/// Reads all of `f` into `room`; returns where it is.
pub(super) fn fill(g: &G, f: &mut From, room: &mut Room) -> std::io::Result<(usize, usize)> {
    if room.e - room.s < 4096 + PAD {
        room.text(g, 4096 + PAD);
    }
    let mut n = 0;
    loop {
        let cap = room.e - PAD - room.s;
        // Nobody else reads or writes here.
        let r = f.read(g.src.room(room.s + n, cap - n))?;
        n += r;
        if r == 0 || n < cap {
            break;
        }
        let size = f.len().max(2 * n);
        let old = room.s;
        room.text(g, size + PAD + 1);
        // It may have grown where it is.
        if room.s != old {
            g.put_text(room.s, &g.src[old..old + n].to_vec());
        }
    }
    let (at, e) = (room.s, room.s + n);
    room.s = (e + PAD).min(room.e);
    Ok((at, e))
}

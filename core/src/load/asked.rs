//! Files that macros name: `include!` and the like, and modules that a macro declares.
use super::cut::lex_whole;
use super::find::{dir_of, fill, head, inner_dir, join, read, sym_text, From, Place, Task, IN_BLOCK};
use super::{Cut, Dir, File, DEEP, ENV, TEXT, UNSET};
use crate::{
    collect::{self, Chunk, Kid},
    glob::*,
    lex::{k, s, Token},
};
use std::sync::atomic::Ordering::*;

impl G {
    /// Notes where the modules of chunk `c`, whose numbers are `mods`, have their files.
    pub fn note_dirs(&self, c: &Chunk, mods: &collect::Mods) {
        if c.file.is_none() && c.paths.is_empty() {
            return;
        }
        let mut d = self.files.dirs.lock().unwrap();
        if let Some(f) = c.file {
            d.insert(mods.up[0], Dir::File(f));
        }
        for p in &c.paths {
            d.insert(ModId::at(mods.base + p.module), Dir::Path(p.path));
        }
    }
    /// The same for module `m` that a macro made, with `#[path]`.
    pub fn note_path(&self, m: ModId, path: u32) {
        self.files.dirs.lock().unwrap().insert(m, Dir::Path(path));
    }
    /// Reads the file of module `m`, that a macro declared by `kid` in module `up`. Returns where its tokens start and
    /// end.
    pub fn load_late(&self, m: ModId, up: ModId, kid: Kid) -> (u32, u32) {
        let (at, around) = self.place_of_late(up, &kid);
        let Kid { tok, name, path } = kid;
        // One room for all: a crate may have hundreds of these files.
        let mut room = self.files.room.lock().unwrap_or_else(|e| e.into_inner());
        let task = Task { id: 0, tok, name, path: path.unwrap_or(NONE), at, up: around };
        let (file, p) = read(self, &task, &mut room);
        let c = lex_whole(self, file, p, &mut room).unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
        self.files.late.lock().unwrap().push(c);
        if self.mac.procs.peek() {
            self.files.named.lock().unwrap().push((m, c));
        }
        self.files.dirs.lock().unwrap().insert(m, Dir::File(file));
        (c.base, c.base + c.n)
    }
    /// Where the files of module `up` are, in which a macro declares `kid`, and the file around it.
    fn place_of_late(&self, up: ModId, kid: &Kid) -> (Place, &'static File) {
        // Out of a file that `include!` put there: relative to that.
        let included = self.cut(self.srcpos(kid.tok)).map(|c| c.file).filter(|f| f.inc.is_some());
        // Modules in blocks between that file and the new one: their names and paths.
        let mut between = vec![];
        let mut module = up;
        let (place, file) = loop {
            if let Some(f) = included.filter(|f| f.inc == Some(module)) {
                break ((f.dir.clone(), 0), f);
            }
            let dir = self.files.dirs.lock().unwrap().get(&module).copied();
            match dir {
                Some(Dir::File(f)) => break ((f.dir.clone(), f.rel), f),
                Some(Dir::Path(p)) => between.push((0, Some(p))),
                None if self.modules[module].block => {
                    if kid.path.is_none() && between.iter().all(|x| x.1.is_none()) {
                        fail(kid.tok, IN_BLOCK)
                    }
                }
                None => between.push((self.modules[module].name, None)),
            }
            module = self.modules[module].parent;
        };
        let place = between
            .into_iter()
            .rev()
            .fold(place, |place, (name, path)| inner_dir(self, place, name, path.unwrap_or(NONE)));
        (place, file)
    }
    /// What `include!` and the like need, for the call at `at`. Files are found from the one with the outermost call.
    pub fn beside(&self, at: u32, name: &str) -> String {
        self.cut(self.srcpos(at))
            .map_or(name.into(), |c| join(&dir_of(c.file.path.strip_prefix(TEXT).unwrap_or(&c.file.path)), name))
    }
    /// `name`: a path, whose tokens are wanted; one after `TEXT`; or a variable after `ENV`, for which `UNSET` and its
    /// name may come. Each is read once, and the image of a library has all of them, as its bodies are compiled later
    /// and elsewhere: what is not known when that is made is noted, and then all is done again. `into`: the module that
    /// gets the items in it, or `NONE`.
    pub fn asset(&self, at: u32, name: &str, into: Option<ModId>) -> Result<&'static Cut, String> {
        let q = self.srcpos(at);
        if !self.mine(q) {
            return self.asset_of_other(q, name);
        }
        let mut room = self.files.room.lock().unwrap_or_else(|e| e.into_inner());
        if into.is_none() {
            if let Some(c) = self.files.late.lock().unwrap().iter().find(|c| is_asset(c, name)) {
                return Ok(c);
            }
        }
        let (mut from, path) = self.open_asset(name)?;
        let (s, e) = fill(self, &mut from, &mut room).map_err(|e| e.to_string())?;
        let up = self.cut(q).map(|c| c.file);
        let deep = up.map_or(0, |f| f.deep) + 1;
        if deep > DEEP {
            return Err("files are nested too deeply".into());
        }
        let toks = !name.starts_with('<');
        // An earlier go would have had it, but for an error that comes now.
        // The names in one with tokens need their numbers before any body is read. Another one may come late, unless
        // the image is there by now, which must have it.
        let needed = into.is_none() && (toks || self.files.kept.peek());
        if needed && self.files.fixed.load(Relaxed) && !self.files.known.iter().any(|x| x == name) {
            self.files.wanted.lock().unwrap().push(name.into());
            if toks {
                fail(at, "`include!` is read in another go");
            }
        }
        let (s, p) = if toks { head(self, s, e) } else { (s, s) };
        // Before an expression a first line `#!..` is an error.
        let p = if into.is_none() { s } else { p };
        let dir = dir_of(&path);
        let file: &'static File =
            Box::leak(Box::new(File { dir, up, deep, inc: into, by: at, ..File::old(path.leak(), s, e, u32::MAX) }));
        let c = if toks {
            lex_whole(self, file, p, &mut room).unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)))
        } else {
            if room.te - room.t < 2 {
                room.toks(self, 2);
            }
            room.t += 2;
            &*Box::leak(Box::new(Cut::new(s, e, room.t as u32 - 2, 0, file)))
        };
        self.files.late.lock().unwrap().push(c);
        Ok(c)
    }
    /// The same for the crate with the token `q`, which is in an image or done.
    fn asset_of_other(&self, q: u32, name: &str) -> Result<&'static Cut, String> {
        let root = self.crate_at(q).root;
        self.files
            .old
            .iter()
            .chain(self.files.others.iter())
            .filter(|o| self.crate_at(o.first()).root == root)
            .flat_map(|o| o.all())
            .find(|c| is_asset(c, name))
            .ok_or_else(|| format!("couldn't find `{name}` in the library"))
    }
    /// Where the text of an asset comes from, and what it is called: a variable that is not set has a name of its own.
    fn open_asset(&self, name: &str) -> Result<(From, String), String> {
        let Some(variable) = name.strip_prefix(ENV) else {
            let path = match self.given {
                Some(_) => name,
                None => name.strip_prefix(TEXT).unwrap_or(name),
            };
            return Ok((From::open(self, path).map_err(|e| e.to_string())?, name.into()));
        };
        let value = match &self.given {
            Some(given) => given.get(name).copied(),
            None => self.var(variable).map(|x| &*x.leak().as_bytes()),
        };
        Ok(match value {
            Some(value) => (From::Text(value), name.into()),
            None => (From::Text(&[]), format!("{UNSET}{variable}")),
        })
    }
    /// Reads all that can be seen to be needed in bodies, once the items are known: names in included files must have
    /// their numbers before any body is read, and an image is made before that.
    pub fn assets(&self) {
        if self.given.is_none() && self.syms.occurs("include_str") {
            crate::attrform::files_of_docs(self);
        }
        let root = self.cut(self.base.tok).map_or(0, |c| c.base);
        for n in self.files.known.iter() {
            self.try_asset(root, n);
        }
        if let Some(given) = &self.given {
            let have: Vec<&str> = self.files.all().iter().map(|c| c.file.path).collect();
            let named = |n: &str| !n.starts_with('<') || n.starts_with(TEXT) || n.starts_with(ENV);
            let mut l: Vec<&String> = given.keys().filter(|n| !have.contains(&n.as_str()) && named(n)).collect();
            l.sort();
            for n in l {
                self.try_asset(root, n);
            }
        }
        let macros = ["include", "include_str", "include_bytes", "env", "option_env"];
        if macros.iter().any(|n| self.syms.occurs(n)) {
            // Not `expansions`: the rest of a piece that was given back may be another crate's by now.
            for (s, e) in self.mac.space.kept() {
                self.assets_between(s, e);
            }
            for c in self.files.cuts.iter() {
                self.assets_between(c.base, c.base + c.n);
            }
            // Files that these name follow.
            let late = |i: usize| self.files.late.lock().unwrap().get(i).copied();
            let mut i = 0;
            while let Some(c) = late(i) {
                self.assets_between(c.base, c.base + c.n);
                i += 1;
            }
        }
        self.files.fixed.store(true, Relaxed);
    }
    /// What is wrong with it is told where it is used.
    fn try_asset(&self, q: u32, name: &str) {
        let _ = guard(|| self.asset(q, name, None));
    }
    /// Reads what the macros in these tokens name.
    fn assets_between(&self, from: u32, to: u32) {
        for q in from..to {
            let t = self.tok(q);
            if t.kind() != k::MACID
                || !(s::INCLUDE..=s::OPTION_ENV).contains(&t.payload())
                || self.tok(q + 1) != k::BANG
            {
                continue;
            }
            let group = q + 2;
            let Some((v, _)) = self.plain_str(group + 1, group + self.tok(group).payload()) else {
                continue;
            };
            let name = match t.payload() {
                n if n >= s::ENV => format!("{ENV}{v}"),
                s::INCLUDE => self.beside(q, &v),
                _ => format!("{TEXT}{}", self.beside(q, &v)),
            };
            self.try_asset(q, &name);
        }
    }
    /// The string at `q`, and what is behind it, if no macro of the crate has to be expanded for that.
    fn plain_str(&self, q: u32, e: u32) -> Option<(String, u32)> {
        let t = self.tok(q);
        if q >= e {
            return None;
        }
        if t.kind() == k::STR {
            return Some((sym_text(self, t.payload()), q + 1));
        }
        if t.kind() != k::MACID || self.tok(q + 1) != k::BANG {
            return None;
        }
        let (mut a, b) = (q + 3, q + 2 + self.tok(q + 2).payload());
        let mut o = String::new();
        match t.payload() {
            s::ENV => {
                let (n, _) = self.plain_str(a, b)?;
                let c = self.asset(q, &format!("{ENV}{n}"), None).ok()?;
                o = String::from_utf8_lossy(&self.src[c.s..c.e]).into();
            }
            s::CONCAT => {
                while a < b {
                    let (x, c) = self.plain_str(a, b)?;
                    o += &x;
                    // Else the macro itself tells what is wrong.
                    if c < b && self.tok(c) != k::COMMA {
                        return None;
                    }
                    a = c + 1;
                }
            }
            _ => return None,
        }
        Some((o, b + 1))
    }
}
/// Is this the asset `name`, or the variable that is not set? Not what gives items to a module.
fn is_asset(c: &Cut, name: &str) -> bool {
    let is_unset = || {
        let of = c.file.path.strip_prefix(UNSET);
        of.is_some() && of == name.strip_prefix(ENV)
    };
    c.file.inc.is_none() && (c.file.path == name || is_unset())
}

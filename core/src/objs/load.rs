//! Which object files a program needs, and how they are put together.
use super::{asked::who_defines, file::Def, file::*, *};

/// What a name of a C library stands for, and whether another definition may take its place.
#[derive(Clone, Copy)]
struct Definition {
    spot: Spot,
    weak: bool,
}

/// A section, if it is not left out, and the file that it is from, for messages.
struct Section {
    sec: Option<Sec>,
    path: String,
}

/// What a relocation refers to, once sections have the numbers that they have in the program.
enum Target {
    At(Spot),
    Name { name: Name, weak: bool },
}

struct Relocation {
    sec: usize,
    at: usize,
    kind: K,
    to: Target,
    add: i64,
}

/// The state of `Objects::load`.
struct Loader {
    /// The fns and statics of the program that others may use, by their names.
    own: HashMap<String, LinkedBits>,
    defined: HashMap<Name, Definition>,
    /// Those of all files that are needed, one behind the other.
    sections: Vec<Section>,
    relocations: Vec<Relocation>,
}

impl Objects {
    /// Takes from the static libraries `l` what `names`, the imports, ask for, and what that asks for; more imports go
    /// to the end of `names`. `known`: is it certain that the system has this name? `most`: what the statics of the
    /// program are aligned to of which each thread has a copy. Those of the libraries come last, and
    /// `link::place_thread_statics` goes on behind them. `files`: what is in `l`, if somebody has read it.
    pub fn load(
        g: &G,
        l: &[String],
        files: Vec<File>,
        names: &mut Vec<&str>,
        most: usize,
        known: &dyn Fn(&str) -> bool,
    ) -> Objects {
        let mut o = Objects { align: 1, ..Default::default() };
        if l.is_empty() {
            return o;
        }
        let files = if files.is_empty() { read(g, l) } else { files };
        let mut l = Loader { own: own(g), defined: HashMap::new(), sections: vec![], relocations: vec![] };
        let files = l.needed(g, files, names);
        l.put_together(files);
        o.place(&mut l.sections, most);
        for (i, n) in names.iter().enumerate() {
            if let Some(x) = l.spot(n) {
                o.local.insert(i, x);
            }
        }
        for r in std::mem::take(&mut l.relocations) {
            let r = o.connect(&l, r, names, known);
            o.rels.push(r);
        }
        let nothing = || Sec { bytes: &[], size: 0, align: 1, data: false, at: 0, part: None };
        o.secs = l.sections.into_iter().map(|s| s.sec.unwrap_or_else(nothing)).collect();
        o
    }

    /// Gives all sections their places.
    fn place(&mut self, sections: &mut [Section], most: usize) {
        for s in sections.iter_mut().filter_map(|s| s.sec.as_mut()).filter(|s| s.part.is_none()) {
            self.align = self.align.max(s.align);
            let end = if s.data { &mut self.data } else { &mut self.text };
            s.at = align_up(*end, s.align);
            *end = s.at + s.size;
        }
        // The lists of all files one behind the other, as the linker script of a C compiler has it.
        use ListKind::*;
        for kind in [AtStart, AtEnd, BeforeAll, Descriptors, Threads] {
            let mut l: Vec<(Part, &mut Sec)> = sections
                .iter_mut()
                .filter_map(|s| s.sec.as_mut())
                .filter_map(|s| Some((s.part.filter(|part| part.list == kind)?, s)))
                .collect();
            if l.is_empty() {
                continue;
            }
            l.sort_by_key(|x| x.0);
            let of_program = if kind == Threads { most } else { 8 };
            let align = l.iter().map(|x| x.1.align).fold(of_program.max(8), usize::max);
            (self.data, self.align) = (align_up(self.data, align), self.align.max(align));
            let from = self.data;
            for (_, s) in l {
                s.at = if kind == Threads {
                    align_up(self.data, s.align)
                } else {
                    self.data
                };
                self.data = s.at + s.size;
            }
            let span = Span { at: from, size: self.data - from };
            self.lists[kind as usize] = span;
            if kind == Threads {
                (self.thread_size, self.thread_align) = (span.size, align);
            }
        }
    }

    /// Finds out what a relocation refers to. What the program does not have is an import, and so is what is asked for
    /// through a pointer: imports have one.
    fn connect(&mut self, l: &Loader, r: Relocation, names: &mut Vec<&str>, known: &dyn Fn(&str) -> bool) -> Rel {
        let Relocation { sec, at, kind, to, add } = r;
        let by_pointer = matches!(kind, K::Got | K::GotPage | K::GotOff);
        let to = match to {
            Target::At(spot) if by_pointer => {
                let known = self.local.iter().find(|x| *x.1 == spot).map(|x| *x.0);
                let i = known.unwrap_or_else(|| {
                    names.push("");
                    names.len() - 1
                });
                self.local.insert(i, spot);
                To::Import(i)
            }
            Target::At(spot) => To::At(spot),
            Target::Name { name, weak } => {
                let spot = l.spot(name).or((weak && !known(name)).then_some(Spot::Zero));
                match spot {
                    Some(spot) if !by_pointer => To::At(spot),
                    _ => {
                        let i = names.iter().position(|x| *x == name).unwrap_or_else(|| {
                            names.push(name);
                            names.len() - 1
                        });
                        if let Some(spot) = spot {
                            self.local.insert(i, spot);
                        }
                        To::Import(i)
                    }
                }
            }
        };

        let path = &l.sections[sec].path;
        let mut list = None;
        if let To::At(Spot::Sec(s, _)) = to {
            match &l.sections[s].sec {
                None => no(path, "a reference to a section that is left out"),
                Some(s) => list = s.part.map(|part| part.list),
            }
        }
        if kind == K::TlvOff && list != Some(ListKind::Descriptors) {
            no(path, "thread-local data of another library");
        }
        let kind = if kind == K::Abs && list == Some(ListKind::Threads) {
            K::TlvAt
        } else {
            kind
        };
        Rel { sec, at, kind, to, add }
    }
}

/// See `Loader::own`.
fn own(g: &G) -> HashMap<String, LinkedBits> {
    let exports = g.exports.lock().unwrap().clone();
    exports
        .iter()
        .filter(|x| x.1 != crate::linknames::ALLOCATOR)
        .map(|x| x.0)
        .filter(|f| match f.get() {
            Linked::Static(c) => g.consts[c].import.is_none(),
            Linked::Fn(f) => g.fns[f].has_body(),
        })
        .map(|f| (g.exported_name(f).to_string(), f))
        .collect()
}

impl Loader {
    /// Where the program has `name`, if it does.
    fn spot(&self, name: &str) -> Option<Spot> {
        let own = self.own.get(name).map(|f| Spot::Own(*f));
        own.or_else(|| self.defined.get(name).map(|d| d.spot))
    }

    /// The files that are needed, in the order in which that is found.
    fn needed(&self, g: &G, files: Vec<File>, names: &[&str]) -> Vec<File> {
        let has = who_defines(&files);
        let (mut need, mut taken): (Vec<usize>, Vec<bool>) = (vec![], vec![false; files.len()]);
        let mut take = |n: &str, need: &mut Vec<usize>| {
            if let Some(&i) = has.get(n).filter(|_| !self.own.contains_key(n)) {
                if !std::mem::replace(&mut taken[i], true) {
                    need.push(i);
                }
            }
        };
        for n in names.iter().filter(|n| !crate::elf::of_system(g, n)) {
            take(n, &mut need);
        }
        let mut next = 0;
        while let Some(&i) = need.get(next) {
            next += 1;
            for s in &files[i].syms {
                if s.global && matches!(s.def, Def::None { weak: false }) {
                    take(s.name, &mut need);
                }
            }
        }
        let mut files: Vec<Option<File>> = files.into_iter().map(Some).collect();
        need.iter().map(|i| files[*i].take().unwrap()).collect()
    }

    /// Sections of all files get numbers, and names their definitions.
    fn put_together(&mut self, files: Vec<File>) {
        // Those that several files may ask for: name, size, alignment.
        let mut commons: Vec<(Name, usize, usize)> = vec![];
        let mut first = 0;
        for f in &files {
            self.define(f, first, &mut commons);
            first += f.secs.len();
        }
        for f in files {
            self.add(f);
        }
        for (name, size, align) in commons {
            if self.spot(name).is_some() {
                continue;
            }
            let spot = Spot::Sec(self.sections.len(), 0);
            self.defined.insert(name, Definition { spot, weak: false });
            let sec = Sec { bytes: &[], size, align: align.max(1), data: true, at: 0, part: None };
            self.sections.push(Section { sec: Some(sec), path: String::new() });
        }
    }

    /// Notes what the names of `f` stand for, whose sections have the numbers from `first` on.
    fn define(&mut self, f: &File, first: usize, commons: &mut Vec<(Name, usize, usize)>) {
        for s in f.syms.iter().filter(|s| s.global) {
            let spot = match s.def {
                Def::None { .. } => continue,
                Def::Common { size, align } => {
                    match commons.iter_mut().find(|c| c.0 == s.name) {
                        Some(c) => (c.1, c.2) = (c.1.max(size), c.2.max(align)),
                        None => commons.push((s.name, size, align)),
                    }
                    continue;
                }
                Def::Sec(x, offset) => Spot::Sec(first + x, offset),
                Def::Zero => Spot::Zero,
            };
            if self.own.contains_key(s.name) {
                if s.weak {
                    continue;
                }
                fail(0, format!("symbol `{}` is defined in the program and in `{}`", s.name, f.path));
            }
            match self.defined.get(s.name) {
                Some(_) if s.weak => {}
                Some(Definition { weak: false, .. }) => {
                    fail(0, format!("symbol `{}` is defined several times, also in `{}`", s.name, f.path))
                }
                _ => {
                    self.defined.insert(s.name, Definition { spot, weak: s.weak });
                }
            }
        }
    }

    /// Adds the sections and relocations of `f`.
    fn add(&mut self, f: File) {
        let first = self.sections.len();
        for RawRel { sec, at, kind, to, add } in f.rels {
            let kind = match kind {
                K::Diff((s, offset), size) => K::Diff((first + s, offset), size),
                _ => kind,
            };
            let to = match to {
                Raw::Sec(s, offset) => Target::At(Spot::Sec(first + s, offset)),
                Raw::Sym(i) => {
                    let s = &f.syms[i];
                    match s.def {
                        Def::Sec(x, offset) if !s.global => Target::At(Spot::Sec(first + x, offset)),
                        Def::Zero if !s.global => Target::At(Spot::Zero),
                        Def::None { weak } => Target::Name { name: s.name, weak },
                        _ => Target::Name { name: s.name, weak: false },
                    }
                }
            };
            self.relocations.push(Relocation { sec: first + sec, at, kind, to, add });
        }
        for sec in f.secs {
            self.sections.push(Section { sec, path: f.path.clone() });
        }
    }
}

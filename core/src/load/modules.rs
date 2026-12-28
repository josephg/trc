//! The files of a crate, from its root on, read by several threads.
use super::cut::{lex_at, lex_whole};
use super::find::{dir_of, head, inner_dir, read, Task, IN_BLOCK};
use super::{lone, Cut, Dir, File, Room, BIG, MADE, PAD, RUNTIME, TOKS};
use crate::{
    collect::{self, Chunk, Kid},
    glob::*,
    memory::{huge_pages, MUCH},
    par::par,
};
use std::sync::{
    atomic::{AtomicUsize, Ordering::*},
    Mutex,
};

/// What came of a file: its chunks, and the number of the first of the files it names.
type Got = Result<(&'static File, Vec<Chunk>, usize), CompileError>;

struct Work<'g> {
    g: &'g G,
    queue: Mutex<Vec<Task>>,
    /// Tasks that are not finished.
    left: AtomicUsize,
    ids: AtomicUsize,
    bytes: AtomicUsize,
    got: Mutex<Vec<(usize, Got)>>,
    cuts: Mutex<Vec<&'static Cut>>,
}

impl Work<'_> {
    /// Queues the files that `chunks` of `file` name. They get numbers in a row, from the one returned on.
    fn kids(&self, file: &'static File, chunks: &[Chunk]) -> usize {
        let n = chunks.iter().filter(|c| c.kid.is_some()).count();
        if n == 0 {
            return 0;
        }
        let (first, mut id, mut l, mut around) = (self.ids.fetch_add(n, Relaxed), 0, Vec::with_capacity(n), vec![]);
        for c in chunks {
            c.around(&mut around);
            let Some(Kid { tok, name, path }) = c.kid else { continue };
            // The last one is the module itself.
            let l0 = &around[..around.len() - 1];
            if path.is_none() && l0.iter().rev().take_while(|x| x.path.is_none()).any(|x| x.name.is_none()) {
                fail(tok, IN_BLOCK);
            }
            let at = l0
                .iter()
                .filter_map(|x| Some((x.name?, x.path.unwrap_or(NONE))))
                .fold((file.dir.clone(), file.rel), |d, (name, path)| inner_dir(self.g, d, name, path));
            l.push(Task { id: first + id, tok, name, path: path.unwrap_or(NONE), at, up: file });
            id += 1;
        }
        self.left.fetch_add(n, SeqCst);
        // The one on top of the queue is the first: this does not matter.
        l.reverse();
        self.queue.lock().unwrap().extend(l);
        first
    }
    fn one(&self, t: &Task, room: &mut Room, got: &mut Vec<(usize, Got)>, cuts: &mut Vec<&'static Cut>) {
        let g = self.g;
        let r = guard(|| {
            let (file, p) = read(g, t, room);
            let n = file.e - file.s;
            let old = self.bytes.fetch_add(n, Relaxed);
            if old < MUCH && old + n >= MUCH {
                huge_pages(true);
            }
            let c = lex_whole(g, file, p, room).unwrap_or_else(|e| e.raise());
            cuts.push(c);
            let l = collect::walk(g, c.base, c.base + c.n, collect::Begins::File);
            let k = self.kids(file, &l);
            (file, l, k)
        });
        got.push((t.id, r));
        self.left.fetch_sub(1, SeqCst);
    }
    /// Works on the queue until all is done, or `stop` says so.
    fn run(&self, stop: impl Fn(&Vec<Task>) -> bool) {
        let (mut room, mut got, mut cuts) = (Room::default(), vec![], vec![]);
        let mut tired = 0;
        loop {
            let t = {
                let mut q = self.queue.lock().unwrap();
                if stop(&q) {
                    break;
                }
                q.pop()
            };
            match t {
                Some(t) => {
                    self.one(&t, &mut room, &mut got, &mut cuts);
                    tired = 0;
                }
                None => {
                    if self.left.load(SeqCst) == 0 {
                        break;
                    }
                    crate::par::wait(&mut tired);
                }
            }
        }
        self.got.lock().unwrap().extend(got);
        self.cuts.lock().unwrap().extend(cuts);
    }
    /// Works on the queue until all files are read. `threads`, `more`: as in `load`.
    fn all(&self, threads: &mut usize, more: bool) {
        let (g, lone) = (self.g, lone(self.g));
        g.files.large.put(if lone {
            usize::MAX
        } else {
            g.files.text.load(Relaxed) + *threads * BIG
        });
        // A small crate is read before the others have woken up.
        let worth_more = || {
            if more {
                self.bytes.load(Relaxed) > 32 << 10
            } else {
                *threads > 1
            }
        };
        loop {
            self.run(|q| g.syms.crowded() || !lone && q.len() > 1 && worth_more());
            if !g.syms.crowded() {
                break;
            }
            g.syms.get_mut().grow();
        }
        if !self.queue.lock().unwrap().is_empty() {
            if more {
                *threads = 8;
            }
            if *threads > 1 && g.syms.small() {
                g.syms.get_mut().grow();
            }
        }
        while self.left.load(SeqCst) != 0 {
            if g.syms.crowded() {
                g.syms.get_mut().grow();
            }
            par(if lone { 1 } else { *threads }, |_| self.run(|_| g.syms.crowded()));
        }
        if more {
            *threads = (*threads).min(1 + self.bytes.load(Relaxed) / (32 << 10));
        }
    }
    /// Notes what was read, and puts the chunks of these files among those of the root file.
    fn joined(self, chunks: Vec<Chunk>) -> Result<Vec<Chunk>, CompileError> {
        let all = self.g.files.cuts.get_mut();
        all.extend(self.cuts.into_inner().unwrap());
        all.sort_unstable_by_key(|c| c.base);
        let mut got = self.got.into_inner().unwrap();
        got.sort_unstable_by_key(|x| x.0);
        in_order(chunks, 0, &mut got.into_iter().map(|x| Some(x.1)).collect::<Vec<_>>())
    }
}

/// Loads the crate: `len` bytes of the root file are in place. `rt`: what the compiler adds to core. `threads`: how
/// many there are; if `more`, they may be more, depending on the size. `first` is to be done before anything is cut
/// into tokens.
pub fn load(
    g: &G,
    first: impl FnOnce() -> Result<(), CompileError>,
    at: crate::image::Free,
    len: usize,
    rt: &str,
    threads: &mut usize,
    more: bool,
) -> Result<Vec<Chunk>, CompileError> {
    if at.toks.max((at.text + TOKS).saturating_sub(MADE)) + len > TOKS - PAD - 2 * crate::memory::PAGE {
        fail(0, "file too large");
    }
    let end = at.text + len;
    let (s, p) = head(g, at.text, end);
    let root: &'static File =
        Box::leak(Box::new(File { dir: dir_of(&g.path), ..File::old(g.path.clone().leak(), s, end, 0) }));
    first()?;
    let own = lex_at(g, root, p, at.toks + p - at.text)?;
    g.files.cuts.get_mut().push(own); // before the walk, for the line of an error in it
    let mut chunks = guard(|| collect::walk(g, own.base, own.base + own.n, collect::Begins::Crate))?;
    g.files.dirs.lock().unwrap().insert(g.root.peek(), Dir::File(root));
    if chunks.iter().any(|c| c.kid.is_some()) {
        let work = Work {
            g,
            queue: Default::default(),
            left: 0.into(),
            ids: 0.into(),
            bytes: len.into(),
            got: Default::default(),
            cuts: Default::default(),
        };
        work.kids(root, &chunks);
        work.all(threads, more);
        chunks = work.joined(chunks)?;
    }
    if !rt.is_empty() {
        chunks.extend(own_file(g, "<runtime>", rt, RUNTIME)?);
    }
    Ok(chunks)
}
/// A file that comes with the compiler.
fn own_file(g: &G, name: &str, text: &str, rank: u32) -> Result<Vec<Chunk>, CompileError> {
    let mut room = Room::new(g, text.len() + PAD);
    let (s, e) = (room.s, room.s + text.len());
    g.put_text(s, text.as_bytes());
    let file: &'static File = Box::leak(Box::new(File::old(String::from(name).leak(), s, e, rank)));
    let c = lex_whole(g, file, s, &mut room)?;
    let all = g.files.cuts.get_mut();
    all.push(c);
    all.sort_unstable_by_key(|c| c.base);
    Ok(collect::walk(g, c.base, c.base + c.n, collect::Begins::Middle))
}
/// Puts the chunks of all files in the order of the source, or returns the first error in it. `first`: the number of
/// the first file that `chunks` name.
fn in_order(chunks: Vec<Chunk>, first: usize, got: &mut [Option<Got>]) -> Result<Vec<Chunk>, CompileError> {
    let mut out: Vec<Chunk> = vec![];
    let mut rank = 0;
    // What is left of the files around.
    let mut stack = vec![(chunks.into_iter(), first)];
    while let Some((l, next)) = stack.last_mut() {
        let Some(c) = l.next() else {
            stack.pop();
            continue;
        };
        let kid = c.kid.is_some();
        out.push(c);
        if !kid {
            continue;
        }
        *next += 1;
        let (file, mut l, k) = got[*next - 1].take().unwrap()?;
        rank += 1;
        file.rank.store(rank, Relaxed);
        // `#![cfg]` takes the whole module away.
        if l[0].is_off {
            out.last_mut().unwrap().unname();
        }
        l[0].file = Some(file);
        stack.push((l.into_iter(), k));
    }
    Ok(out)
}

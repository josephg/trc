//! Memory in a process that stays. A crate that is read again gets new rows, and so do all that need it: then nobody
//! refers to the old version any more, and what it has filled is given back here. Its numbers are not used again.
//! docs/design/engine.md.
use crate::{edits, glob::*, project, shared, util::VArr};
use std::{
    collections::{BTreeSet, HashSet},
    sync::Mutex,
};

/// Gives back what the versions of crates in `dead` have, by the numbers of their windows, and what was made for types
/// with one of `closures` in them, whose bodies were read again. `g`: any crate of the project that is not among them.
/// No thread may be at work. All of this can wait: nobody asks for any of it.
pub fn bury(g: &'static G, mut dead: HashSet<u16>, mut closures: HashSet<u32>) {
    // After a build that has failed some come twice.
    static BURIED: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());
    let mut buried = BURIED.lock().unwrap();
    dead.retain(|no| buried.insert(*no));
    drop(buried);
    let dead = &dead;
    if dead.is_empty() {
        if !closures.is_empty() {
            edits::drop_code(g, |_| false, &edits::Gone::new(g, &closures, dead));
        }
        return;
    }
    unlink(g, dead);
    let is_dead = |row: u32| dead.contains(&shared::crate_of_row(row));
    // What was made of their bodies, and of those of others for their types.
    for c in g.base.clos..g.clos.len() as u32 {
        let x = g.clos.at(c as usize);
        if x.own != NOWN && is_dead(x.own) || x.own == NOWN && dead.contains(&shared::crate_of_piece(x.tok)) {
            closures.insert(c);
            edits::give_back(g, std::mem::replace(&mut x.kept, std::ptr::null()) as usize);
        }
    }
    for no in dead {
        let (a, b) = shared::crate_window(*no).rows;
        let end = |v: usize| b.min(v as u32).max(a);
        for f in a..end(shared::rows_end(*no, 6)) {
            edits::give_back(g, g.gbodies.raw_get(f) as usize);
            g.gbodies.set(f as usize, std::ptr::null());
        }
        for c in a..end(shared::rows_end(*no, 7)) {
            edits::give_back(g, g.kbodies.raw_get(c) as usize);
            g.kbodies.set(c as usize, std::ptr::null());
        }
    }
    g.wbodies.lock().unwrap().retain(|k, x| {
        let gone = is_dead(k & !(7 << 29));
        if gone {
            edits::give_back(g, x.get().copied().unwrap_or(0));
        }
        !gone
    });
    g.cbodies.lock().unwrap().retain(|k, p| {
        let gone = is_dead(k.0);
        if gone {
            edits::give_back(g, *p);
        }
        !gone
    });
    let gone = edits::Gone::new(g, &closures, dead);
    let stale = |f: u32| {
        if f & CLOF != 0 {
            closures.contains(&(f & !CLOF))
        } else {
            is_dead(f)
        }
    };
    edits::drop_code(g, stale, &gone);
    g.taken.forget(stale);
    // The memory itself: nobody reads that again. The text stays: names of all crates are where one was first seen.
    for no in dead {
        let w = shared::crate_window(*no);
        project::clear_rows(g, w.rows);
        shared::clear_pieces(g, *no);
        if let Some(h) = project::version(*no) {
            h.let_go();
        }
        shared::forget_names(*no);
        shared::forget_rows(*no);
        unsafe { project::drop_version(*no) };
    }
}

/// Moves bodies together if much of the memory for them is not needed.
pub fn close_up(g: &'static G) {
    let [all, needed, empty] = crate::ir::filled(g);
    if all - empty < needed + needed / 4 + 8 {
        return;
    }
    crate::ir::close_up(g, |f| {
        for row in project::filled_rows().into_iter().flat_map(|x| x.0 as usize..x.1 as usize) {
            for t in [&g.gbodies, &g.kbodies] {
                let mut p = t.raw_get(row as u32) as usize;
                if p > 4 {
                    f(&mut p);
                    t.set(row, p as *const _);
                }
            }
        }
        for c in 0..g.clos.len() {
            let x = g.clos.at(c);
            let mut p = x.kept as usize;
            f(&mut p);
            x.kept = p as *const _;
        }
        for x in g.wbodies.lock().unwrap().values_mut() {
            if let Some(mut p) = x.get().copied() {
                f(&mut p);
                *x = std::sync::Arc::new(p.into());
            }
        }
        g.cbodies.lock().unwrap().values_mut().for_each(&mut *f);
        g.done.iter().for_each(|d| d.owners(f));
    });
}
/// Takes their impls and trait items out of the lists of all.
fn unlink(g: &G, dead: &HashSet<u16>) {
    let is_dead = |i: u32| dead.contains(&shared::crate_of_row(i - 1));
    // Gives the new first one, and how many there are less.
    fn relink(first: u32, is_dead: impl Fn(u32) -> bool, next: impl Fn(u32) -> *mut u32) -> (u32, u32) {
        let (mut head, mut last, mut less) = (first, 0, 0);
        let mut i = first;
        while i != 0 {
            let n = unsafe { *next(i) };
            if is_dead(i) {
                less += 1;
                if last == 0 {
                    head = n;
                } else {
                    unsafe { *next(last) = n };
                }
            } else {
                last = i;
            }
            i = n;
        }
        (head, less)
    }
    if let Some(l) = &g.lists {
        for e in l.impls.new_ones() {
            let (first, less) = relink(e.val, is_dead, |i| &raw mut g.timpls.at(i as usize - 1).next);
            if less != 0 {
                let x = l.impls.at((e.key >> 32) as u32, e.key as u32 - 1);
                x.put(0, e.ty - less);
                x.put(1, first);
            }
        }
    }
    for n in 0..g.syms.count() as u32 {
        let first = g.tsym.raw_get(n);
        if first != 0 {
            let (now, less) = relink(first, is_dead, |i| &raw mut g.titems.at(i as usize - 1).next);
            if less != 0 {
                g.tsym.set(n as usize, now);
            }
        }
    }
}

impl G {
    /// Gives back the tables that belong to this crate alone.
    fn let_go(&self) {
        fn clear<T>(v: &VArr<T>) {
            crate::util::clear(v.raw_start(), v.cap() * std::mem::size_of::<T>());
        }
        clear(&self.imports);
        clear(&self.steps);
        clear(&self.impls);
        clear(&self.assoc);
        clear(&self.inners);
        clear(&self.sels);
        clear(&self.nds);
        clear(&self.tails);
        clear(&self.dynb);
        self.dtarget.iter().for_each(clear);
        let (p, n) = self.names.memory();
        crate::util::clear(p, n * std::mem::size_of::<crate::ids::NameSlot>());
        self.selmap.let_go();
    }
}

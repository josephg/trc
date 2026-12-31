//! The memory in which a program is put together.
use super::*;
use crate::memory::{all_used, reserve, will_fill, Stretch};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Where the program is put together: around the code of the first `kept` batches, which one worker made one behind the
/// other and which have no gaps between them, in the room that `Code` keeps in front of its buffer and after it. So the
/// code of a small program is never copied. The rest of that worker's code is put aside: between its instances there
/// may be some of the library's image. Without such batches it is a new place.
pub struct Site {
    pub img: Stretch,
    kept: usize,
    /// The worker, and its code from byte `aside_from` on.
    worker: u32,
    aside_from: usize,
    aside: Vec<u8>,
}

impl Site {
    pub fn new<C: Gen>(cgs: &[C], batches: &[Batch], bases: &[usize], total: usize, threads: usize) -> Self {
        let first = &batches[0];
        let code = cgs[first.worker as usize].code();
        if first.start == 0 && bases[0] == crate::macho::HEADER_ROOM && total <= code.whole().len() {
            let fits_behind = |i: &usize| {
                let (b, before) = (&batches[*i], &batches[*i - 1]);
                b.worker == first.worker && b.start == before.end && bases[*i] == bases[0] + b.start as usize
            };
            let kept = 1 + (1..batches.len()).take_while(fits_behind).count();
            let end = batches[kept - 1].end as usize;
            // Not if more has to be put aside than stays. The code of an image comes behind that of a small program.
            if kept == batches.len() || code.n - end <= end {
                if total > end && total - end < crate::memory::HUGE {
                    code.soon_used(end, total);
                }
                return Site {
                    img: code.whole().cut(0, total),
                    kept,
                    worker: first.worker,
                    aside_from: end,
                    aside: code.cut_tail(end),
                };
            }
        }
        let img = if crate::project::on() {
            image_memory(total)
        } else {
            reserve(total)
        };
        if threads == 1 {
            will_fill(img, total);
        } else {
            all_used(threads, &[img], |n, f| drop(crate::par::map(threads, n, |_| (), |_, i| f(i))));
        }
        Site { img, kept: 0, worker: NONE, aside_from: 0, aside: vec![] }
    }

    /// Copies the code of batch `i` to its place, offset `at`, if it is not there.
    #[inline]
    pub fn copy<C: Gen>(&self, cgs: &[C], b: &Batch, i: usize, at: usize) {
        if i >= self.kept {
            let (start, end) = (b.start as usize, b.end as usize);
            self.img.put(
                at,
                if b.worker == self.worker {
                    &self.aside[start - self.aside_from..end - self.aside_from]
                } else {
                    cgs[b.worker as usize].code().part(start, end)
                },
            );
        }
    }
}

/// `f` for each batch, on several threads. One takes the batches that begin in the next 64 KB: most instances are tiny.
pub fn each_batch(threads: usize, bases: &[usize], f: impl Fn(usize) + Sync) {
    const SHARE: usize = 1 << 16;
    let next = AtomicUsize::new(0);
    let shares = bases.last().map_or(0, |b| b / SHARE + 1);
    crate::par::par(threads.min(shares), |_| loop {
        let k = next.fetch_add(1, Relaxed);
        if k >= shares {
            break;
        }
        let first = bases.partition_point(|b| *b < k * SHARE);
        for i in first..bases.len() {
            if bases[i] >= (k + 1) * SHARE {
                break;
            }
            f(i);
        }
    });
}

thread_local!(
    /// Memory in which this thread puts a program together; until `image_is_written`.
    static IMAGE: std::cell::Cell<Stretch> = const { std::cell::Cell::new(Stretch::NOTHING) }
);
fn image_memory(total: usize) -> Stretch {
    let all = crate::memory::lend(total);
    IMAGE.set(all);
    all
}
/// Nobody needs the last program of this thread any more.
pub fn image_is_written() {
    let all = IMAGE.replace(Stretch::NOTHING);
    if all.len() != 0 {
        crate::memory::hand_back(all);
    }
}

/// New memory for a finished program, which all threads will write.
pub fn new_image(n: usize, threads: usize) -> Stretch {
    let all = reserve(n);
    all_used(threads, &[all], |n, f| drop(crate::par::map(threads, n, |_| (), |_, i| f(i))));
    all
}

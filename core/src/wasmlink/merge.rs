//! Instances with the same code are one.
use super::numbers::*;
use crate::{cg::*, glob::*, keys::BatchId, link::*, util::*, wasm::*};

/// Of instances with the same code only the first stays: those of a generic fn for two types with the same layout, for
/// example. The first `ours` batches have none, and those without arguments are none without the code of the image,
/// where the result has to be the same. The result: `Order::batch_of` without those that are gone.
pub(super) fn merge(g: &G, cgs: &[Wasm], fnpos: &VArr<FnPlace, FnId>, ours: usize, o: &mut Order) -> BatchOf {
    let mut m = Merger { cgs, fnpos, o, same: BatchId::at(0).run(o.batches.len() as u32).collect() };
    let twice = m.with_the_same_bytes(m.able(g, ours));
    // Those that call the same may be the same once that is one.
    for _ in 0..4 {
        if !m.find(&twice) {
            break;
        }
    }
    let same = m.same;

    // The new number of each batch.
    let mut new: Vec<BatchId> = Vec::with_capacity(same.len());
    let mut all = Vec::with_capacity(same.len());
    for (k, &first) in same.iter().enumerate() {
        new.push(if first.row() == k {
            all.push(o.batches[k]);
            BatchId::at(all.len() as u32 - 1)
        } else {
            new[first.row()]
        });
    }
    let named = o
        .batch_of
        .changed(|batch| (same[batch.row()] == batch).then(|| new[batch.row()]));
    o.batch_of = o.batch_of.changed(|batch| Some(new[batch.row()]));
    o.batches = all;
    named
}

/// A batch, and a hash of its bytes.
type Hashed = (u64, BatchId);

struct Merger<'a> {
    cgs: &'a [Wasm],
    fnpos: &'a VArr<FnPlace, FnId>,
    o: &'a Order,
    /// For each batch the one that stays in its place.
    same: Vec<BatchId>,
}

impl Merger<'_> {
    fn batch(&self, k: BatchId) -> &Batch {
        &self.o.batches[k.row()]
    }

    fn worker(&self, b: &Batch) -> &Wasm {
        &self.cgs[b.worker as usize]
    }

    fn code(&self, b: &Batch) -> &[u8] {
        self.worker(b).code().part(b.start as usize, b.end as usize)
    }

    /// The batches that may go.
    fn able(&self, g: &G, ours: usize) -> Vec<BatchId> {
        let mut able = vec![false; self.o.batches.len()];
        for (i, batch) in self.o.batch_of.all() {
            let x = g.inst(i as usize);
            able[batch.row()] = batch.row() >= ours && x.f.as_fn().is_none_or(|f| f < NBF || g.fns[f].is_generic());
        }
        let numbers = BatchId::at(0).run(able.len() as u32);
        numbers.filter(|k| able[k.row()]).collect()
    }

    /// Those whose bytes are there twice, in order. All bytes are looked at only of those that end the same.
    fn with_the_same_bytes(&self, able: Vec<BatchId>) -> Vec<Hashed> {
        let again = |mut l: Vec<Hashed>| -> Vec<Hashed> {
            l.sort_unstable();
            l.chunk_by(|a, b| a.0 == b.0)
                .filter(|c| c.len() > 1)
                .flatten()
                .copied()
                .collect()
        };
        let end = |b: &Batch| {
            let c = self.code(b);
            c.last_chunk::<8>().map_or(0, |c| u64::from_le_bytes(*c))
                ^ (c.len() as u64) << 40
                ^ ((b.end_reloc - b.first_reloc) as u64) << 24
        };
        let all = |b: &Batch| {
            self.code(b).chunks(8).fold(0, |h, c| {
                let mut w = [0; 8];
                w[..c.len()].copy_from_slice(c);
                mix(h ^ u64::from_le_bytes(w), 0x9E37_79B9_7F4A_7C15)
            })
        };
        let twice = again(able.into_iter().map(|k| (end(self.batch(k)), k)).collect());
        let mut twice = again(twice.into_iter().map(|(_, k)| (all(self.batch(k)), k)).collect());
        twice.sort_unstable_by_key(|t| t.1);
        twice
    }

    /// Finds those that are the same as an earlier one, as far as is known what they call. Were there any?
    fn find(&mut self, twice: &[Hashed]) -> bool {
        let mut seen: crate::HashMap<u64, BatchId, Bh> = Default::default();
        let mut found = false;
        for &(bytes, k) in twice {
            if self.same[k.row()] != k {
                continue;
            }
            let b = self.batch(k);
            let hash = b.relocs(self.cgs).iter().fold(bytes, |h, r| {
                let (kind, x) = self.to(self.worker(b), r.target);
                mix(h ^ ((kind as u64) << 58 ^ x), 0x9E37_79B9_7F4A_7C15)
            });
            let first = *seen.entry(hash).or_insert(k);
            if first != k && self.alike(self.batch(first), b) {
                self.same[k.row()] = first;
                found = true;
            }
        }
        for (_, k) in twice {
            self.same[k.row()] = self.same[self.same[k.row()].row()];
        }
        found
    }

    /// Where a relocation leads, by batch and not by instance: a kind and a number.
    fn to(&self, worker: &Wasm, target: u32) -> (u32, u64) {
        let kind = target >> 30;
        match Target::of(target) {
            Target::Code(x) | Target::Address(x) => {
                let instance = x.as_instance().or_else(|| match self.fnpos[FnId::at(x.bits())].get() {
                    // One of an image that is named as itself.
                    Where::Instance(i) => Some(i),
                    _ => None,
                });
                match instance {
                    Some(i) => {
                        let batch = self.o.batch_of.get(i).expect("code that is called is in the program");
                        (kind, self.same[batch.row()].bits() as u64)
                    }
                    None => (kind + 5, x.bits() as u64),
                }
            }
            // Workers have their own numbers for signatures.
            Target::Signature(i) => (4, worker.isigs[i]),
            Target::Object(_) | Target::Help(_) => (kind + 5, (target & 0x3fff_ffff) as u64),
        }
    }

    fn alike(&self, a: &Batch, b: &Batch) -> bool {
        let (x, y) = (self.worker(a), self.worker(b));
        let sigs = |b: &Batch| fns_in(self.cgs, b).iter().map(|f| f.sig);
        let (of_a, of_b) = (a.relocs(self.cgs), b.relocs(self.cgs));
        self.code(a) == self.code(b)
            && sigs(a).eq(sigs(b))
            && of_a.len() == of_b.len()
            && of_a
                .iter()
                .zip(of_b)
                .all(|(p, q)| p.at - a.start == q.at - b.start && self.to(x, p.target) == self.to(y, q.target))
    }
}

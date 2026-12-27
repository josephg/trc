//! Finds in finished code what can be estimated: innermost loops without other jumps, and straight pieces.

use crate::decode::{decode, Failure, Inst};
use crate::elf::{Elf, Function};
use crate::forms::Forms;
use std::ops::Range;

/// A function, taken apart.
pub struct Body {
    pub insts: Vec<Inst>,
    /// Where bytes were that are no known instruction.
    pub unknown: Vec<(u64, Failure)>,
}

pub fn body(forms: &Forms, elf: &Elf, function: &Function) -> Body {
    let mut body = Body { insts: vec![], unknown: vec![] };
    let code = elf.code(function.address..function.address + function.size).unwrap_or(&[]);
    let mut at = 0;
    while at < code.len() {
        let address = function.address + at as u64;
        match decode(forms, &code[at..], address) {
            Ok(inst) => {
                at += inst.length as usize;
                body.insts.push(inst);
            }
            Err(failure) => {
                // The next byte may well be the middle of an instruction, so nothing behind it in the block is told.
                body.unknown.push((address, failure));
                at += 1;
            }
        }
    }
    body
}

impl Body {
    /// Where the instruction at `address` is in `insts`.
    fn position(&self, address: u64) -> Option<usize> {
        self.insts.binary_search_by_key(&address, |x| x.address).ok()
    }

    fn has_gap(&self, range: &Range<usize>) -> bool {
        let part = &self.insts[range.clone()];
        part.windows(2).any(|x| x[0].address + x[0].length as u64 != x[1].address)
    }

    /// Loops that are one piece: a jump back to a place with no other jump or call in between, and none into it.
    pub fn loops(&self) -> Vec<Range<usize>> {
        let mut targets: Vec<usize> = self
            .insts
            .iter()
            .filter_map(|x| x.target())
            .filter_map(|x| self.position(x))
            .collect();
        targets.sort();
        let mut loops = vec![];
        for (end, inst) in self.insts.iter().enumerate().filter(|x| x.1.form.is_branch) {
            let Some(start) = inst.target().and_then(|x| self.position(x)).filter(|x| *x <= end) else {
                continue;
            };
            let range = start..end + 1;
            let leaves = |x: &Inst| x.form.is_branch || x.form.is_call || x.form.is_return;
            let is_plain = !self.insts[start..end].iter().any(leaves) && !self.has_gap(&range);
            let next_target = targets.partition_point(|x| *x <= start);
            if is_plain && targets.get(next_target).is_none_or(|x| *x > end) {
                loops.push(range);
            }
        }
        loops
    }

    /// Pieces that are run from their start to their end.
    pub fn blocks(&self) -> Vec<Range<usize>> {
        let mut starts: Vec<usize> = self
            .insts
            .iter()
            .filter_map(|x| x.target())
            .filter_map(|x| self.position(x))
            .collect();
        for (n, inst) in self.insts.iter().enumerate() {
            let next = self.insts.get(n + 1);
            let is_gap = next.is_some_and(|x| inst.address + inst.length as u64 != x.address);
            if inst.form.is_branch || inst.form.is_return || inst.form.is_call || is_gap {
                starts.push(n + 1);
            }
        }
        starts.extend([0, self.insts.len()]);
        starts.sort();
        starts.dedup();
        starts.retain(|x| *x <= self.insts.len());
        starts.windows(2).map(|x| x[0]..x[1]).filter(|x| !x.is_empty()).collect()
    }
}

//! Follows addresses, to see which reads get what an earlier instruction has just written.
//!
//! Two addresses are only compared if they are made of the same unknown values: a register that nobody changed since, or
//! that only got numbers added. All others are taken to be different places, as llvm-mca does. That the dependencies
//! through memory belong into such an estimate is from the paper on OSACA (Laukemann et al., arXiv 2409.08108, 3) and
//! from arXiv 2402.14567; this code is our own.

use crate::decode::{Inst, Operand, Place};
use crate::registers::{Part, Reg};
use std::collections::VecDeque;

/// A value that nothing is known of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Unknown(u32);

/// `unknown + offset`. Without the unknown, a number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Value {
    unknown: Option<Unknown>,
    offset: i64,
}

impl Value {
    fn plus(self, n: i64) -> Value {
        Value { offset: self.offset.wrapping_add(n), ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Term {
    unknown: Unknown,
    times: i64,
}

/// A piece of memory.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Span {
    /// What its address is made of, besides `start`. Sorted.
    terms: Vec<Term>,
    segment: Option<Reg>,
    start: i64,
    bytes: i64,
}

impl Span {
    fn may_compare(&self, other: &Span) -> bool {
        self.terms == other.terms && self.segment == other.segment
    }

    fn end(&self) -> i64 {
        self.start.wrapping_add(self.bytes)
    }

    fn overlaps(&self, other: &Span) -> bool {
        self.may_compare(other) && self.start < other.end() && other.start < self.end()
    }

    /// `other` lies within it.
    fn contains(&self, other: &Span) -> bool {
        self.may_compare(other) && self.start <= other.start && other.end() <= self.end()
    }

    /// They begin so near to each other.
    pub fn is_near(&self, other: &Span, distance: i64) -> bool {
        self.may_compare(other) && (self.start - other.start).abs() < distance
    }

    pub fn bytes(&self) -> i64 {
        self.bytes
    }
}

/// What each integer register has, and some places in memory: what is kept in the frame comes back as it was.
pub struct Values {
    registers: [Value; 16],
    memory: VecDeque<(Span, Value)>,
    next: u32,
}

/// So many places in memory are remembered.
const PLACES: usize = 64;

const RSP: u8 = 4;

impl Default for Values {
    fn default() -> Values {
        let mut next = 0;
        let registers = std::array::from_fn(|_| fresh(&mut next));
        Values { registers, memory: VecDeque::new(), next }
    }
}

fn fresh(next: &mut u32) -> Value {
    *next += 1;
    Value { unknown: Some(Unknown(*next)), offset: 0 }
}

/// What an instruction reads and writes in memory.
#[derive(Default, Debug)]
pub struct Touched {
    pub read: Option<Span>,
    pub written: Option<Span>,
}

impl Values {
    fn register(&self, number: u8) -> Value {
        self.registers[usize::from(number)]
    }

    fn set(&mut self, number: u8, value: Value) {
        self.registers[usize::from(number)] = value;
    }

    fn span(&self, place: &Place, inst: &Inst) -> Option<Span> {
        let mut span = Span {
            terms: vec![],
            segment: place.segment,
            start: place.offset,
            bytes: place.bytes? as i64,
        };
        for (reg, times) in [(place.base, 1), (place.index, place.scale as i64)] {
            let value = match reg {
                None => continue,
                Some(Reg::Rip) => {
                    span.start = span.start.wrapping_add_unsigned(inst.address + inst.length as u64);
                    continue;
                }
                Some(Reg::Int(n, Part::Quad)) => self.register(n),
                Some(_) => return None,
            };
            span.start = span.start.wrapping_add(value.offset.wrapping_mul(times));
            if let Some(unknown) = value.unknown {
                match span.terms.iter_mut().find(|x| x.unknown == unknown) {
                    Some(term) => term.times += times,
                    None => span.terms.push(Term { unknown, times }),
                }
            }
        }
        span.terms.sort();
        Some(span)
    }

    fn stack(&self, offset: i64) -> Option<Span> {
        let value = self.register(RSP);
        let terms = value.unknown.map(|unknown| Term { unknown, times: 1 }).into_iter().collect();
        Some(Span { terms, segment: None, start: value.offset + offset, bytes: 8 })
    }

    /// What the instruction does with memory, by the registers as they are before it. Then changes them as it does.
    pub fn step(&mut self, inst: &Inst) -> Touched {
        let form = &inst.form;
        let is_push = form.name.starts_with("PUSH64");
        let is_pop = form.name.starts_with("POP64");
        let mut touched = Touched::default();
        if is_push {
            touched.written = self.stack(-8);
        } else if is_pop {
            touched.read = self.stack(0);
        }
        if let Some(span) = inst.place().and_then(|x| self.span(x, inst)) {
            if form.loads && !is_pop {
                touched.read = Some(span.clone());
            }
            if form.stores && !is_push {
                touched.written = Some(span);
            }
        }
        if is_push || is_pop {
            let moved = self.register(RSP).plus(if is_push { -8 } else { 8 });
            self.set(RSP, moved);
        }
        let new = self.result(inst).or_else(|| self.loaded(inst, touched.read.as_ref()?));
        if let Some(written) = &touched.written {
            self.memory.retain(|x| !x.0.overlaps(written));
            if let ("MOV64mr", Some(Operand::Reg(Reg::Int(n, Part::Quad)))) = (&form.name[..], inst.operands.last()) {
                self.remember(written.clone(), self.register(*n));
            }
        }
        let implicit = form
            .implicit_defs
            .iter()
            .copied()
            .filter(|x| !(is_push || is_pop) || x.whole() != Reg::RSP);
        for reg in inst.explicit_defs().filter_map(|x| x.1).chain(implicit) {
            if let Reg::Int(n, _) = reg {
                let value = new.unwrap_or_else(|| fresh(&mut self.next));
                self.set(n, value);
            }
        }
        touched
    }

    fn remember(&mut self, place: Span, value: Value) {
        if self.memory.len() == PLACES {
            self.memory.pop_front();
        }
        self.memory.push_back((place, value));
    }

    /// What a load gets: always the same from the same place, until something is written there.
    fn loaded(&mut self, inst: &Inst, place: &Span) -> Option<Value> {
        if inst.form.name != "MOV64rm" {
            return None;
        }
        if let Some((_, value)) = self.memory.iter().find(|x| x.0 == *place) {
            return Some(*value);
        }
        let value = fresh(&mut self.next);
        self.remember(place.clone(), value);
        Some(value)
    }

    /// The new value of the register that the instruction writes, if it can be told.
    fn result(&self, inst: &Inst) -> Option<Value> {
        let value = |n: usize| match inst.operands.get(n) {
            Some(Operand::Reg(Reg::Int(n, Part::Quad))) => Some(self.register(*n)),
            _ => None,
        };
        let number = |n: usize| match inst.operands.get(n) {
            Some(Operand::Number(n)) => Some(*n),
            _ => None,
        };
        match &inst.form.name[..] {
            "MOV64rr" | "MOV64rr_REV" => value(1),
            "MOV64ri" | "MOV64ri32" => Some(Value { unknown: None, offset: number(1)? }),
            "MOV32ri" => Some(Value { unknown: None, offset: number(1)? as u32 as i64 }),
            "ADD64ri8" | "ADD64ri32" | "ADD64i32" => Some(value(1)?.plus(number(2)?)),
            "SUB64ri8" | "SUB64ri32" | "SUB64i32" => Some(value(1)?.plus(number(2)?.wrapping_neg())),
            "XOR32rr" | "XOR64rr" if inst.operands.get(1) == inst.operands.get(2) => {
                Some(Value { unknown: None, offset: 0 })
            }
            "INC64r" => Some(value(1)?.plus(1)),
            "DEC64r" => Some(value(1)?.plus(-1)),
            "LEA64r" => {
                let place = inst.place()?;
                match (place.base?, place.index) {
                    (Reg::Int(n, Part::Quad), None) => Some(self.register(n).plus(place.offset)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// Where a read gets its bytes from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Found<T> {
    /// From the cache.
    Nothing,
    /// All of them from one write that has not reached the cache yet.
    Forwarded { by: T, same_start: bool },
    /// From several writes, or from one and the cache: it has to wait until they are done.
    Blocked { by: Vec<T> },
}

/// The last writes.
pub struct Writes<T> {
    last: VecDeque<(Span, T)>,
    limit: usize,
}

impl<T: Copy> Writes<T> {
    /// `limit`: how many wait to be written to the cache at most.
    pub fn new(limit: usize) -> Writes<T> {
        Writes { last: VecDeque::new(), limit }
    }

    pub fn add(&mut self, span: Span, by: T) {
        if self.last.len() == self.limit {
            self.last.pop_front();
        }
        self.last.push_back((span, by));
    }

    pub fn find(&self, read: &Span) -> Found<T> {
        let mut by = vec![];
        // Bytes that no later write has.
        let mut missing = vec![read.start..read.end()];
        for (span, writer) in self.last.iter().rev().filter(|x| x.0.overlaps(read)) {
            let new = missing.iter().any(|x| span.start < x.end && x.start < span.end());
            if !new {
                continue;
            }
            if by.is_empty() && span.contains(read) {
                return Found::Forwarded { by: *writer, same_start: span.start == read.start };
            }
            by.push(*writer);
            let rest = |x: &std::ops::Range<i64>| [x.start..x.end.min(span.start), x.start.max(span.end())..x.end];
            missing = missing.iter().flat_map(rest).filter(|x| x.start < x.end).collect();
        }
        if by.is_empty() {
            Found::Nothing
        } else {
            by.reverse();
            Found::Blocked { by }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(start: i64, bytes: i64) -> Span {
        Span { terms: vec![Term { unknown: Unknown(1), times: 1 }], segment: None, start, bytes }
    }

    #[test]
    fn finds_writes() {
        let mut writes = Writes::new(4);
        writes.add(span(0, 16), 'a');
        writes.add(span(16, 16), 'b');
        assert_eq!(writes.find(&span(0, 32)), Found::Blocked { by: vec!['a', 'b'] });
        assert_eq!(writes.find(&span(4, 4)), Found::Forwarded { by: 'a', same_start: false });
        assert_eq!(writes.find(&span(32, 4)), Found::Nothing);
        assert_eq!(writes.find(&span(24, 16)), Found::Blocked { by: vec!['b'] });
        writes.add(span(0, 32), 'c');
        assert_eq!(writes.find(&span(0, 32)), Found::Forwarded { by: 'c', same_start: true });
        writes.add(span(8, 4), 'd');
        assert_eq!(writes.find(&span(0, 16)), Found::Blocked { by: vec!['c', 'd'] });
    }

    #[test]
    fn others_are_elsewhere() {
        let mut writes = Writes::new(4);
        writes.add(Span { terms: vec![], ..span(0, 16) }, 'a');
        assert_eq!(writes.find(&span(0, 16)), Found::Nothing);
    }
}

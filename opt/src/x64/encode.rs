//! From instructions with their places to bytes. Floats are done by the VEX forms, as the rest of `max` needs x86-64-v3 anyway.
use super::*;
use crate::func::{Func, Note};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goes {
    Symbol(Symbol),
    /// A call of whatever tells about the panic: it knows the place by where it was called from.
    Trap(Trap),
}
/// Four bytes at `at` that are to become the distance from `at` to the goal, with `add`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Relocation {
    pub at: usize,
    pub to: Goes,
    pub add: i64,
}
#[derive(Clone, Debug, Default)]
pub struct Output {
    pub bytes: Vec<u8>,
    pub relocations: Vec<Relocation>,
    /// Where the code behind each call with a note is.
    pub notes: Vec<(usize, Note)>,
    /// How far above the stack pointer the return address is.
    pub above: u32,
    /// How far above it each place in the frame is.
    pub slots: Table<Slot, u32>,
    /// The registers that it keeps for its caller, in the order in which they are pushed, and how much of the frame is below them.
    pub kept: Vec<Register>,
    pub frame: u32,
}

/// What the last field of an instruction names.
#[derive(Clone, Copy, Debug)]
enum Rm {
    Register(u8),
    Memory {
        base: u8,
        index: Option<(u8, u8)>,
        offset: i32,
    },
    Symbol(Symbol, i32),
}
#[derive(Clone, Copy)]
enum Prefix {
    No = 0,
    P66 = 1,
    F3 = 2,
    F2 = 3,
}
use Prefix::*;

pub fn encode(f: &Func, code: &Code, a: &Allocation) -> Output {
    let mut e = Encoder::new(f, code, a);
    let mut parts = vec![];
    for n in 0..code.blocks.len() {
        e.block(n);
        parts.push(Part {
            bytes: std::mem::take(&mut e.out),
            relocations: std::mem::take(&mut e.relocations),
            notes: std::mem::take(&mut e.notes),
            jumps: std::mem::take(&mut e.jumps),
            table: e.table.take(),
        });
    }
    let above = e.frame + 8 * e.kept.len() as u32;
    Output { above, slots: e.slots, kept: e.kept, frame: e.frame, ..join(parts) }
}
/// A jump at the end of a block: with a condition, or without.
type Jump = (Option<Condition>, Goal);
/// A block, with places counted from its beginning.
#[derive(Clone)]
struct Part {
    bytes: Vec<u8>,
    relocations: Vec<Relocation>,
    notes: Vec<(usize, Note)>,
    jumps: Vec<Jump>,
    /// It ends with a jump by a table of these, whose distance belongs at that place.
    table: Option<(usize, Vec<Goal>)>,
}
/// Where each jump ends up that leads to blocks that only jump on.
fn ends(parts: &[Part]) -> Vec<Goal> {
    let only_jumps = |p: &Part| match p.jumps[..] {
        [(None, to)] if p.bytes.is_empty() => Some(to),
        _ => None,
    };
    let end = |mut n| {
        // One that jumps to itself does so for ever, and stays.
        for _ in 0..parts.len() {
            match only_jumps(&parts[n]) {
                Some(to) if to != n => n = to,
                _ => break,
            }
        }
        n
    };
    (0..parts.len()).map(end).collect()
}
/// Many ways that lead to the same jump by a table, as in the loop of an interpreter, get one of their own each: what comes next depends
/// on where one comes from, and the processor foresees that better if the jumps lie apart.
fn repeat_choices(parts: &mut Vec<Part>) {
    /// From so many ways on, up to so many, and of so many bytes at most.
    const WAYS: std::ops::RangeInclusive<usize> = 3..=32;
    const BYTES: usize = 140;
    const LONG: usize = 64;
    const STEPS: usize = 6;
    let to = ends(parts);
    let is_plain = |n: usize| parts[n].notes.is_empty();
    // What is to be there several times: the block that ends with the table, or one that asks something and then goes there, and those
    // behind it.
    let mut chains: Vec<Vec<usize>> = vec![];
    for a in (0..parts.len()).filter(|n| to[*n] == *n) {
        let Some((None, t)) = parts[a].jumps.last() else {
            continue;
        };
        if parts[*t].table.is_none() || !is_plain(a) || a == *t {
            continue;
        }
        chains.push(vec![a, *t]);
    }
    // And those before, one by one: what only moves something, or asks whether it goes on.
    let mut done = 0;
    while let Some(c) = chains.get(done).filter(|_| chains.len() < LONG).cloned() {
        done += 1;
        let leads = |l: &usize| {
            to[*l] == *l && !c.contains(l) && is_plain(*l) && parts[*l].jumps.iter().any(|j| to[j.1] == c[0])
        };
        if c.len() < STEPS {
            chains.extend((0..parts.len()).filter(leads).map(|l| [&[l][..], &c].concat()));
        }
    }
    chains.retain(|c| c.iter().map(|n| parts[*n].bytes.len()).sum::<usize>() <= BYTES);
    let mut wanted: Vec<Option<&Vec<usize>>> = vec![None; parts.len()];
    for c in &chains {
        let comes = |x: &usize| {
            !c.contains(x) && to[*x] == *x && matches!(parts[*x].jumps.last(), Some((None, g)) if to[*g] == c[0])
        };
        let from: Vec<usize> = (0..parts.len()).filter(comes).collect();
        if WAYS.contains(&from.len()) {
            from.into_iter().for_each(|x| wanted[x] = Some(c));
        }
    }
    if wanted.iter().all(|w| w.is_none()) {
        return;
    }
    // Copies lie right behind who comes there; so all numbers change.
    let mut number = vec![];
    let mut next = 0;
    for w in &wanted {
        number.push(next);
        next += 1 + w.map_or(0, |c| c.len());
    }
    let mut all: Vec<Part> = vec![];
    for (x, w) in wanted.iter().enumerate() {
        for (k, n) in std::iter::once(&x).chain(w.iter().copied().flatten()).enumerate() {
            let mut p = parts[*n].clone();
            // Where this copy goes on is the next one, which comes right behind it.
            let next = w.and_then(|c| c.get(k)).map(|next| (*next, all.len() + 1));
            let goes = |g: usize| next.filter(|x| to[g] == x.0).map_or(number[g], |x| x.1);
            p.jumps.iter_mut().for_each(|j| j.1 = goes(j.1));
            p.table.iter_mut().flat_map(|t| &mut t.1).for_each(|g| *g = number[*g]);
            all.push(p);
        }
    }
    *parts = all;
}
/// Jumps go at once where they end up, and none goes to what comes next anyway.
fn straighten(parts: &mut [Part]) {
    let to = ends(parts);
    // Nobody comes to those any more, but for the entry.
    let is_left: Vec<bool> = (0..parts.len()).map(|n| n == 0 || to[n] == n).collect();
    for n in 0..parts.len() {
        if !is_left[n] {
            parts[n].jumps.clear();
            continue;
        }
        let next = (n + 1..parts.len()).find(|x| is_left[*x]);
        for g in parts[n].table.iter_mut().flat_map(|t| &mut t.1) {
            *g = to[*g];
        }
        let l = &mut parts[n].jumps;
        l.iter_mut().for_each(|j| j.1 = to[j.1]);
        if let [(Some(when), yes), (None, no)] = l[..] {
            if yes == no {
                *l = vec![(None, no)];
            } else if Some(yes) == next {
                *l = vec![(Some(select::opposite(when)), no)];
            } else if no <= n && yes > n {
                // Back into the loop with one jump, and out of it with two.
                *l = vec![(Some(select::opposite(when)), no), (None, yes)];
            }
        }
        if matches!(l.last(), Some((None, to)) if Some(*to) == next) {
            l.pop();
        }
    }
}
/// Puts the blocks behind each other, each jump as short as it can be.
fn join(mut parts: Vec<Part>) -> Output {
    repeat_choices(&mut parts);
    straighten(&mut parts);
    let mut long: Vec<Vec<bool>> = parts.iter().map(|p| vec![false; p.jumps.len()]).collect();
    let size = |j: &Jump, long: bool| match (long, j.0) {
        (false, _) => 2,
        (true, None) => 5,
        (true, Some(_)) => 6,
    };
    let starts = |long: &[Vec<bool>]| {
        let mut at = 0;
        let mut l = vec![];
        for (p, long) in parts.iter().zip(long) {
            l.push(at);
            at += p.bytes.len() + p.jumps.iter().zip(long).map(|(j, l)| size(j, *l)).sum::<usize>();
        }
        l
    };
    // Those that do not reach become long, until all do.
    let start = loop {
        let start = starts(&long);
        let mut changed = false;
        for (n, p) in parts.iter().enumerate() {
            let mut at = start[n] + p.bytes.len();
            for (k, j) in p.jumps.iter().enumerate() {
                at += size(j, long[n][k]);
                if !long[n][k] && i8::try_from(start[j.1] as i64 - at as i64).is_err() {
                    long[n][k] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            break start;
        }
    };
    let mut out = Output::default();
    for (n, Part { bytes, relocations, notes, jumps, .. }) in parts.iter().enumerate() {
        out.notes.extend(notes.iter().map(|x| (x.0 + start[n], x.1)));
        out.relocations
            .extend(relocations.iter().map(|r| Relocation { at: r.at + start[n], ..*r }));
        out.bytes.extend(bytes);
        for (j, &long) in jumps.iter().zip(&long[n]) {
            let by = start[j.1] as i64 - (out.bytes.len() + size(j, long)) as i64;
            match (long, j.0) {
                (false, None) => out.bytes.push(0xeb),
                (false, Some(c)) => out.bytes.push(0x70 | c as u8),
                (true, None) => out.bytes.push(0xe9),
                (true, Some(c)) => out.bytes.extend([0x0f, 0x80 | c as u8]),
            }
            if long {
                out.bytes.extend((by as i32).to_le_bytes());
            } else {
                out.bytes.push(by as i8 as u8);
            }
        }
    }
    // The tables lie behind all code: each entry says how far its goal is from the table.
    for (n, p) in parts.iter().enumerate() {
        let Some((at, goals)) = &p.table else { continue };
        while out.bytes.len() % 4 != 0 {
            out.bytes.push(0xcc);
        }
        let (field, table) = (start[n] + at, out.bytes.len());
        out.bytes[field..field + 4].copy_from_slice(&((table - field - 4) as i32).to_le_bytes());
        for g in goals {
            out.bytes.extend((start[*g] as i64 - table as i64).to_le_bytes()[..4].iter());
        }
    }
    out
}

struct Encoder<'a> {
    code: &'a Code,
    a: &'a Allocation,
    out: Vec<u8>,
    relocations: Vec<Relocation>,
    notes: Vec<(usize, Note)>,
    jumps: Vec<Jump>,
    table: Option<(usize, Vec<Goal>)>,
    slots: Table<Slot, u32>,
    spills: Table<Spill, u32>,
    kept: Vec<Register>,
    frame: u32,
}
impl<'a> Encoder<'a> {
    fn new(f: &Func, code: &'a Code, a: &'a Allocation) -> Self {
        let kept: Vec<Register> = KEPT.into_iter().filter(|r| a.used.contains(r)).collect();
        let mut at = code.outgoing;
        let mut take = |bytes: u32, align: u32| {
            assert!(align <= 16, "the frame is aligned to 16");
            at = at.next_multiple_of(align.max(1));
            at += bytes;
            at - bytes
        };
        let mut slots = Table::default();
        for (_, s) in f.slots.iter() {
            // One of nothing is only a number.
            let is_none = s.bytes == 0 || s.lies.is_some();
            slots.push(if is_none { 0 } else { take(s.bytes, s.align) });
        }
        for (s, d) in f.slots.iter() {
            let (mut d, mut at) = (d, 0);
            let mut home = s;
            while let Some((into, more)) = d.lies {
                (home, d, at) = (into, &f.slots[into], at + more);
            }
            slots[s] = slots[home] + at;
        }
        let mut spills = Table::default();
        for (_, c) in a.spills.iter() {
            let bytes = match c {
                Class::General => 8,
                Class::Float if code.is_long => 32,
                Class::Float => 16,
            };
            spills.push(take(bytes, bytes.min(16)));
        }
        // The call has pushed 8 bytes.
        let pushed = 8 + 8 * kept.len() as u32;
        let calls = |i: &Instruction| matches!(i, Instruction::Call { .. } | Instruction::Trap(_));
        let is_aligned = at > 0 || code.instructions.iter().any(calls);
        // One that calls nobody and keeps nothing needs no frame.
        let frame = if is_aligned {
            (at + pushed).next_multiple_of(16) - pushed
        } else {
            0
        };
        Encoder {
            code,
            a,
            out: vec![],
            relocations: vec![],
            notes: vec![],
            jumps: vec![],
            table: None,
            slots,
            spills,
            kept,
            frame,
        }
    }

    fn block(&mut self, n: usize) {
        let code = self.code;
        let b = &code.blocks[n];
        if n == 0 {
            self.prologue();
        }
        let edge = |from: usize, to: usize| self.a.between.get(&(from, to));
        // Of two ways out each has a block of its own to go to, and the moves for it are there.
        let single = |x: usize| code.blocks[x].next.len() == 1;
        let before = (0..code.blocks.len()).filter(|x| code.blocks[*x].next.contains(&n) && !single(*x));
        let arriving: Vec<Move> = before.filter_map(|x| edge(x, n)).flatten().copied().collect();
        let leaving: Vec<Move> = b
            .next
            .iter()
            .filter(|_| single(n))
            .filter_map(|x| edge(n, *x))
            .flatten()
            .copied()
            .collect();
        self.moves(&arriving);
        let mut skip = false;
        for i in b.from..b.to {
            if std::mem::take(&mut skip) {
                self.moves(self.a.behind.get(&i).map_or(&[], |l| l));
                continue;
            }
            let a = self.a;
            if i + 1 == b.to {
                self.moves(a.before.get(&i).map_or(&[], |l| l));
                self.moves(&leaving);
            } else {
                self.moves(a.before.get(&i).map_or(&[], |l| l));
            }
            self.moves(a.into.get(&i).map_or(&[], |l| l));
            let is_done = i + 1 < b.to && self.sum(i);
            if is_done {
                skip = true;
                continue;
            }
            self.instruction(i);
            self.moves(a.out_of.get(&i).map_or(&[], |l| l));
            self.moves(a.behind.get(&i).map_or(&[], |l| l));
        }
    }
    /// If `i` is a copy to which the next one adds something, both in one.
    fn sum(&mut self, i: usize) -> bool {
        use Instruction as I;
        let code = self.code;
        let (I::Move { to, .. }, I::Alu { op: Alu::Add, wide, to: sum, by }) =
            (&code.instructions[i], &code.instructions[i + 1])
        else {
            return false;
        };
        let (Where::Register(d), Where::Register(a)) = (self.place(i, 0), self.place(i, 1)) else {
            return false;
        };
        let is_between = self.a.behind.contains_key(&i)
            || self.a.before.contains_key(&(i + 1))
            || self.a.into.contains_key(&(i + 1));
        if to != sum || d == a || is_float(d) || is_between || self.place(i + 1, 0) != Where::Register(d) {
            return false;
        }
        let at = match by {
            Source::Constant(n) => Rm::Memory { base: a.0, index: None, offset: *n },
            Source::Value(_) => match self.place(i + 1, 1) {
                Where::Register(b) => Rm::Memory { base: a.0, index: Some((b.0, 0)), offset: 0 },
                Where::Spill(_) => return false,
            },
            Source::Memory(_) => return false,
        };
        self.op(*wide, None, &[0x8d], d.0, at, 0);
        true
    }
    fn prologue(&mut self) {
        for r in self.kept.clone() {
            self.rex(false, 0, 0, r.0, false);
            self.out.push(0x50 | r.0 & 7);
        }
        let sp = Rm::Register(RSP.0);
        if self.frame < 4096 {
            if self.frame != 0 {
                self.immediate(Alu::Sub, Width::B8, sp, self.frame as i32);
            }
            return;
        }
        // Every page is touched on the way down, so that a large frame does not jump over the one that guards the end of the
        // stack.
        self.op(true, None, &[0x8b], R11.0, sp, 0);
        self.immediate(Alu::Sub, Width::B8, Rm::Register(R11.0), (self.frame & !4095) as i32);
        // sub rsp, 4096; or qword [rsp], 0; cmp rsp, r11; jne back
        self.out
            .extend([0x48, 0x81, 0xec, 0, 0x10, 0, 0, 0x48, 0x83, 0x0c, 0x24, 0, 0x4c, 0x39, 0xdc, 0x75, 0xef]);
        if self.frame & 4095 != 0 {
            self.immediate(Alu::Sub, Width::B8, sp, (self.frame & 4095) as i32);
        }
    }
    /// Whoever comes next may use the old instructions, for which the high halves have to be empty.
    fn tidy(&mut self) {
        if self.code.is_long {
            self.out.extend([0xc5, 0xf8, 0x77]);
        }
    }
    fn epilogue(&mut self) {
        self.tidy();
        if self.frame != 0 {
            self.immediate(Alu::Add, Width::B8, Rm::Register(RSP.0), self.frame as i32);
        }
        for r in self.kept.clone().into_iter().rev() {
            self.rex(false, 0, 0, r.0, false);
            self.out.push(0x58 | r.0 & 7);
        }
        self.out.push(0xc3);
    }

    // Bytes.
    fn rex(&mut self, wide: bool, reg: u8, index: u8, base: u8, always: bool) {
        let b = 0x40 | (wide as u8) << 3 | (reg >> 3 & 1) << 2 | (index >> 3 & 1) << 1 | base >> 3 & 1;
        if b != 0x40 || always {
            self.out.push(b);
        }
    }
    /// An instruction with `reg` and `rm`; `behind` is how many bytes come after it.
    fn op(&mut self, wide: bool, prefix: Option<u8>, opcode: &[u8], reg: u8, rm: Rm, behind: usize) {
        self.op_rex(wide, prefix, opcode, reg, rm, behind, false);
    }
    #[allow(clippy::too_many_arguments)]
    fn op_rex(&mut self, wide: bool, prefix: Option<u8>, opcode: &[u8], reg: u8, rm: Rm, behind: usize, always: bool) {
        self.out.extend(prefix);
        let (index, base) = match rm {
            Rm::Register(r) => (0, r),
            Rm::Memory { base, index, .. } => (index.map_or(0, |i| i.0), base),
            Rm::Symbol(..) => (0, 0),
        };
        self.rex(wide, reg, index, base, always);
        self.out.extend(opcode);
        self.rm(reg, rm, behind);
    }
    fn rm(&mut self, reg: u8, rm: Rm, behind: usize) {
        let reg = (reg & 7) << 3;
        match rm {
            Rm::Register(r) => self.out.push(0xc0 | reg | r & 7),
            Rm::Symbol(s, offset) => {
                self.out.push(reg | 5);
                self.relocate(Goes::Symbol(s), offset as i64, behind);
            }
            Rm::Memory { base, index, offset } => {
                // rbp and r13 without an offset mean something else.
                let size = if offset == 0 && base & 7 != 5 {
                    0
                } else if i8::try_from(offset).is_ok() {
                    0x40
                } else {
                    0x80
                };
                match index {
                    Some((i, scale)) => {
                        assert!(i != RSP.0, "rsp is no index");
                        self.out.extend([size | reg | 4, scale << 6 | (i & 7) << 3 | base & 7]);
                    }
                    None if base & 7 == 4 => self.out.extend([size | reg | 4, 0x24]),
                    None => self.out.push(size | reg | base & 7),
                }
                match size {
                    0 => {}
                    0x40 => self.out.push(offset as i8 as u8),
                    _ => self.out.extend(offset.to_le_bytes()),
                }
            }
        }
    }
    fn relocate(&mut self, to: Goes, offset: i64, behind: usize) {
        self.relocations
            .push(Relocation { at: self.out.len(), to, add: offset - 4 - behind as i64 });
        self.out.extend([0; 4]);
    }
    /// A VEX instruction of the first map.
    #[allow(clippy::too_many_arguments)]
    fn vex(&mut self, prefix: Prefix, wide: bool, opcode: u8, reg: u8, second: u8, rm: Rm, behind: usize) {
        self.vex_map(1, prefix, wide, opcode, reg, second, rm, behind);
    }
    #[allow(clippy::too_many_arguments)]
    fn vex_map(&mut self, map: u8, prefix: Prefix, wide: bool, opcode: u8, reg: u8, second: u8, rm: Rm, behind: usize) {
        self.vector_op(map, prefix as u8, wide, false, opcode, reg, second, rm, behind);
    }
    #[allow(clippy::too_many_arguments)]
    fn vector_op(
        &mut self,
        map: u8,
        prefix: u8,
        wide: bool,
        long: bool,
        opcode: u8,
        reg: u8,
        second: u8,
        rm: Rm,
        behind: usize,
    ) {
        let (index, base) = match rm {
            Rm::Register(r) => (0, r),
            Rm::Memory { base, index, .. } => (index.map_or(0, |i| i.0), base),
            Rm::Symbol(..) => (0, 0),
        };
        let last = (!second & 15) << 3 | (long as u8) << 2 | prefix;
        let r = (!reg & 8) << 4;
        if map == 1 && !wide && index < 8 && base < 8 {
            self.out.extend([0xc5, r | last]);
        } else {
            self.out
                .extend([0xc4, r | (!index & 8) << 3 | (!base & 8) << 2 | map, (wide as u8) << 7 | last]);
        }
        self.out.push(opcode);
        self.rm(reg, rm, behind);
    }
    /// The same for an opcode behind 0x0f.
    fn width_op_long(&mut self, width: Width, byte: u8, other: u8, reg: u8, rm: Rm) {
        let prefix = (width == Width::B2).then_some(0x66);
        let opcode = if width == Width::B1 { byte } else { other };
        let always = width == Width::B1 && (4..8).contains(&reg);
        self.op_rex(width == Width::B8, prefix, &[0x0f, opcode], reg, rm, 0, always);
    }
    fn width_op(&mut self, width: Width, byte: u8, other: u8, reg: u8, rm: Rm, behind: usize) {
        let prefix = (width == Width::B2).then_some(0x66);
        let opcode = if width == Width::B1 { byte } else { other };
        let odd = |r: u8| (4..8).contains(&r);
        let always = width == Width::B1 && (odd(reg) || matches!(rm, Rm::Register(r) if odd(r)));
        self.op_rex(width == Width::B8, prefix, &[opcode], reg, rm, behind, always);
    }
    /// How many bytes a constant takes with this width.
    fn write_constant(&mut self, width: Width, n: i32) {
        let bytes = match width {
            Width::B1 => 1,
            Width::B2 => 2,
            Width::B4 | Width::B8 => 4,
        };
        self.out.extend(&n.to_le_bytes()[..bytes]);
    }
    fn constant_bytes(width: Width) -> usize {
        match width {
            Width::B1 => 1,
            Width::B2 => 2,
            Width::B4 | Width::B8 => 4,
        }
    }
    fn immediate(&mut self, op: Alu, width: Width, rm: Rm, n: i32) {
        // As it is on that many bits.
        let n = match width {
            Width::B1 => n as i8 as i32,
            Width::B2 => n as i16 as i32,
            Width::B4 | Width::B8 => n,
        };
        if width == Width::B1 || i8::try_from(n).is_ok() {
            self.width_op(width, 0x80, 0x83, op as u8, rm, 1);
            self.out.push(n as u8);
        } else {
            self.width_op(width, 0x80, 0x81, op as u8, rm, Self::constant_bytes(width));
            self.write_constant(width, n);
        }
    }

    // Places.
    fn in_frame(&self, offset: u32) -> Rm {
        Rm::Memory { base: RSP.0, index: None, offset: offset as i32 }
    }
    fn spill(&self, s: Spill) -> Rm {
        self.in_frame(self.spills[s])
    }
    fn place(&self, i: usize, operand: usize) -> Where {
        self.a.places[&(i, operand)]
    }
    fn register(&self, i: usize, operand: usize) -> u8 {
        match self.place(i, operand) {
            Where::Register(r) => number(r),
            Where::Spill(_) => panic!("operand {operand} of {:?} has to be in a register", self.code.instructions[i]),
        }
    }
    fn any(&self, i: usize, operand: usize) -> Rm {
        match self.place(i, operand) {
            Where::Register(r) => Rm::Register(number(r)),
            Where::Spill(s) => self.spill(s),
        }
    }
    /// `first` is the number of its first operand.
    fn memory(&self, i: usize, first: usize, m: &Memory) -> Rm {
        let (base, offset, more) = match m.base {
            Base::Value(_) => (self.register(i, first), m.offset, 1),
            Base::Symbol(s) => {
                assert!(m.index.is_none(), "there is no room for an index");
                return Rm::Symbol(s, m.offset);
            }
            Base::Slot(s) => (RSP.0, m.offset + self.slots[s] as i32, 0),
            Base::Outgoing(n) => (RSP.0, m.offset + 8 * n as i32, 0),
            Base::Incoming(n) => {
                let above = self.frame as usize + 8 * self.kept.len() + 8 + 8 * n as usize;
                (RSP.0, m.offset + above as i32, 0)
            }
        };
        let index = m.index.map(|(_, scale)| (self.register(i, first + more), scale));
        Rm::Memory { base, index, offset }
    }
    fn source(&self, i: usize, first: usize, s: &Source) -> Result<Rm, i32> {
        match s {
            Source::Value(_) => Ok(self.any(i, first)),
            Source::Memory(m) => Ok(self.memory(i, first, m)),
            Source::Constant(n) => Err(*n),
        }
    }

    fn moves(&mut self, l: &[Move]) {
        // Only one circle is open at a time, and moves from memory to memory do not touch this register.
        for m in in_order(l, |_| Where::Register(FLOAT_SPARE)) {
            self.one_move(m);
        }
    }
    /// Moves all of a vector register that this body uses.
    fn whole(&mut self, op: u8, reg: u8, rm: Rm) {
        self.vector_op(1, 0, false, self.code.is_long, op, reg, 0, rm, 0);
    }
    fn one_move(&mut self, m: Move) {
        use Where::{Register as R, Spill as S};
        match (m.from, m.to) {
            (R(a), R(b)) => match (is_float(a), is_float(b)) {
                (false, false) => self.op(true, None, &[0x8b], b.0, Rm::Register(a.0), 0),
                (false, true) => self.vex(P66, true, 0x6e, number(b), 0, Rm::Register(a.0), 0),
                (true, false) => self.vex(P66, true, 0x7e, number(a), 0, Rm::Register(b.0), 0),
                (true, true) => self.whole(0x28, number(b), Rm::Register(number(a))),
            },
            (R(a), S(s)) => {
                let to = self.spill(s);
                match (is_float(a), m.class) {
                    (false, _) => self.op(true, None, &[0x89], a.0, to, 0),
                    (true, Class::Float) => self.whole(0x11, number(a), to),
                    (true, Class::General) => self.vex(P66, false, 0xd6, number(a), 0, to, 0),
                }
            }
            (S(s), R(b)) => {
                let from = self.spill(s);
                match (is_float(b), m.class) {
                    (false, _) => self.op(true, None, &[0x8b], b.0, from, 0),
                    (true, Class::Float) => self.whole(0x10, number(b), from),
                    (true, Class::General) => self.vex(F3, false, 0x7e, number(b), 0, from, 0),
                }
            }
            (S(a), S(b)) => {
                let words = match m.class {
                    Class::General => 1,
                    Class::Float if self.code.is_long => 4,
                    Class::Float => 2,
                };
                for n in 0..words {
                    let (from, to) = (self.in_frame(self.spills[a] + 8 * n), self.in_frame(self.spills[b] + 8 * n));
                    self.op(true, None, &[0x8b], R11.0, from, 0);
                    self.op(true, None, &[0x89], R11.0, to, 0);
                }
            }
        }
    }

    fn instruction(&mut self, i: usize) {
        use Instruction as I;
        let code = self.code;
        let scalar = |double: bool| if double { F2 } else { F3 };
        let packed = |double: bool| if double { P66 } else { No };
        match &code.instructions[i] {
            I::Move { to, .. } => {
                let (to_place, from) = (self.place(i, 0), self.place(i, 1));
                if to_place != from {
                    self.one_move(Move { from, to: to_place, class: code.classes[*to] });
                }
            }
            I::Constant { bits, .. } => {
                let to = self.register(i, 0);
                if *bits == 0 {
                    self.op(false, None, &[0x33], to, Rm::Register(to), 0);
                } else if let Ok(n) = u32::try_from(*bits) {
                    self.rex(false, 0, 0, to, false);
                    self.out.push(0xb8 | to & 7);
                    self.out.extend(n.to_le_bytes());
                } else if let Ok(n) = i32::try_from(*bits as i64) {
                    self.op(true, None, &[0xc7], 0, Rm::Register(to), 4);
                    self.out.extend(n.to_le_bytes());
                } else {
                    self.rex(true, 0, 0, to, false);
                    self.out.push(0xb8 | to & 7);
                    self.out.extend(bits.to_le_bytes());
                }
            }
            I::Address { wide, at, .. } => {
                let (to, m) = (self.register(i, 0), self.memory(i, 1, at));
                self.op(*wide, None, &[0x8d], to, m, 0);
            }
            I::Load { at, width, signed, .. } => {
                let (to, m) = (self.register(i, 0), self.memory(i, 1, at));
                self.extend(to, m, *width, *signed);
            }
            I::Store { at, width, .. } => {
                let (from, m) = (self.register(i, 0), self.memory(i, 1, at));
                self.width_op(*width, 0x88, 0x89, from, m, 0);
            }
            I::StoreConstant { at, value, width } => {
                let m = self.memory(i, 0, at);
                self.width_op(*width, 0xc6, 0xc7, 0, m, Self::constant_bytes(*width));
                self.write_constant(*width, *value);
            }
            I::LoadFloat { at, real, .. } => {
                let (to, m) = (self.register(i, 0), self.memory(i, 1, at));
                self.vector_op(1, prefix(*real) as u8, false, *real == Real::Long, 0x10, to, 0, m, 0);
            }
            I::StoreFloat { at, real, .. } => {
                let (from, m) = (self.register(i, 0), self.memory(i, 1, at));
                self.vector_op(1, prefix(*real) as u8, false, *real == Real::Long, 0x11, from, 0, m, 0);
            }
            I::Alu { op, wide, by, .. } => {
                let to = self.register(i, 0);
                match self.source(i, 1, by) {
                    Ok(rm) => self.op(*wide, None, &[(*op as u8) << 3 | 3], to, rm, 0),
                    Err(n) => self.immediate(*op, if *wide { Width::B8 } else { Width::B4 }, Rm::Register(to), n),
                }
            }
            I::Compare { width, right, .. } => {
                let left = self.register(i, 0);
                match self.source(i, 1, right) {
                    Ok(rm) => self.width_op(*width, 0x3a, 0x3b, left, rm, 0),
                    Err(n) => self.immediate(Alu::Compare, *width, Rm::Register(left), n),
                }
            }
            I::Test { width, right, .. } => {
                let left = self.register(i, 0);
                match self.source(i, 1, right) {
                    Ok(rm) => self.width_op(*width, 0x84, 0x85, left, rm, 0),
                    Err(n) => {
                        self.width_op(*width, 0xf6, 0xf7, 0, Rm::Register(left), Self::constant_bytes(*width));
                        self.write_constant(*width, n);
                    }
                }
            }
            I::Multiply { wide, by, .. } => {
                let to = self.register(i, 0);
                match self.source(i, 1, by) {
                    Ok(rm) => self.op(*wide, None, &[0x0f, 0xaf], to, rm, 0),
                    Err(n) => match i8::try_from(n) {
                        Ok(n) => {
                            self.op(*wide, None, &[0x6b], to, Rm::Register(to), 1);
                            self.out.push(n as u8);
                        }
                        Err(_) => {
                            self.op(*wide, None, &[0x69], to, Rm::Register(to), 4);
                            self.out.extend(n.to_le_bytes());
                        }
                    },
                }
            }
            I::MultiplyHigh { wide, .. } => {
                let by = self.any(i, 2);
                self.op(*wide, None, &[0xf7], 4, by, 0);
            }
            I::Divide { wide, signed, .. } => {
                let by = self.any(i, 2);
                if *signed {
                    self.rex(*wide, 0, 0, 0, false);
                    self.out.push(0x99);
                } else {
                    self.op(false, None, &[0x33], RDX.0, Rm::Register(RDX.0), 0);
                }
                self.op(*wide, None, &[0xf7], if *signed { 7 } else { 6 }, by, 0);
            }
            I::ShiftBy { op, width, by, .. } => {
                let to = Rm::Register(self.register(i, 0));
                self.width_op(*width, 0xc0, 0xc1, shift_number(*op), to, 1);
                self.out.push(*by);
            }
            I::ShiftFrom { op, wide, .. } => {
                let (to, from, by) = (self.register(i, 0), self.register(i, 1), self.register(i, 2));
                let prefix = match op {
                    Shift::Left => P66,
                    Shift::RightSigned => F3,
                    _ => F2,
                };
                self.vex_map(2, prefix, *wide, 0xf7, to, by, Rm::Register(from), 0);
            }
            I::RotateFrom { wide, by, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                self.vex_map(3, F2, *wide, 0xf0, to, 0, Rm::Register(from), 1);
                self.out.push(*by);
            }
            I::ShiftVariable { op, width, .. } => {
                let to = Rm::Register(self.register(i, 0));
                self.width_op(*width, 0xd2, 0xd3, shift_number(*op), to, 0);
            }
            I::Negate { wide, .. } => {
                let to = Rm::Register(self.register(i, 0));
                self.op(*wide, None, &[0xf7], 3, to, 0);
            }
            I::Extend { width, signed, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                self.extend(to, Rm::Register(from), *width, *signed);
            }
            I::Count { op, wide, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                let opcode = match op {
                    Count::Leading => 0xbd,
                    Count::Trailing => 0xbc,
                    Count::Ones => 0xb8,
                };
                self.op(*wide, Some(0xf3), &[0x0f, opcode], to, Rm::Register(from), 0);
            }
            I::SwapBytes { wide, .. } => {
                let to = self.register(i, 0);
                self.rex(*wide, 0, 0, to, false);
                self.out.extend([0x0f, 0xc8 | to & 7]);
            }
            I::SetIf { when, .. } => {
                let to = self.register(i, 0);
                self.op_rex(false, None, &[0x0f, 0x90 | *when as u8], 0, Rm::Register(to), 0, (4..8).contains(&to));
            }
            I::MoveIf { when, .. } => {
                let (to, from) = (self.register(i, 0), self.any(i, 1));
                self.op(true, None, &[0x0f, 0x40 | *when as u8], to, from, 0);
            }
            I::Float { op, double, b, .. } => {
                let to = self.register(i, 0);
                let is_root = *op == FloatAlu::Sqrt;
                let from = self.source(i, if is_root { 1 } else { 2 }, b).expect("no float is a number");
                // A root has only one operand; the upper half comes from there too, so that it waits for nothing else.
                let second = self.register(i, 1);
                let is_bits = matches!(op, FloatAlu::And | FloatAlu::Xor);
                let prefix = if is_bits { packed(*double) } else { scalar(*double) };
                self.vex(prefix, false, *op as u8, to, second, from, 0);
            }
            I::MaskFloat { equal, double, .. } => {
                let (to, by) = (self.register(i, 0), self.register(i, 1));
                self.vex(scalar(*double), false, 0xc2, to, to, Rm::Register(by), 1);
                self.out.push(if *equal { 0 } else { 4 });
            }
            I::CompareFloat { double, .. } => {
                let (left, right) = (self.register(i, 0), self.register(i, 1));
                self.vex(packed(*double), false, 0x2e, left, 0, Rm::Register(right), 0);
            }
            I::ToFloat { wide, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                self.vex(P66, *wide, 0x6e, to, 0, Rm::Register(from), 0);
            }
            I::FromFloat { wide, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                self.vex(P66, *wide, 0x7e, from, 0, Rm::Register(to), 0);
            }
            I::ConvertToFloat { double, wide, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                // It leaves the upper half as it was, and would wait for that.
                self.vex(No, false, 0x57, to, to, Rm::Register(to), 0);
                self.vex(scalar(*double), *wide, 0x2a, to, to, Rm::Register(from), 0);
            }
            I::ConvertFromFloat { double, wide, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                self.vex(scalar(*double), *wide, 0x2c, to, 0, Rm::Register(from), 0);
            }
            I::ConvertFloat { to_double, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                self.vex(scalar(!to_double), false, 0x5a, to, from, Rm::Register(from), 0);
            }
            I::ThreadAddress { of, .. } => {
                let to = self.register(i, 0);
                // mov to, fs:[0]; lea to, [to + distance]
                self.out.push(0x64);
                self.rex(true, to, 0, 0, false);
                self.out.extend([0x8b, (to & 7) << 3 | 4, 0x25, 0, 0, 0, 0]);
                self.rex(true, to, 0, to, false);
                self.out.extend([0x8d, 0x80 | (to & 7) << 3 | to & 7]);
                if to & 7 == 4 {
                    self.out.push(0x24);
                }
                self.relocate(Goes::Symbol(*of), 0, 0);
            }
            I::Zero { .. } => {
                let to = self.register(i, 0);
                self.vex(No, false, 0x57, to, to, Rm::Register(to), 0);
            }
            I::Vector { op, a, b, c, .. } => {
                let to = self.register(i, 0);
                let mut next = 1;
                let a = a.map(|_| {
                    next += 1;
                    self.register(i, next - 1)
                });
                let from = self.source(i, next, b).expect("no vector is a number");
                next += code.operands_of(b);
                let number = match c {
                    Some(_) if !op.keeps => Some(self.register(i, next) << 4),
                    _ => op.number,
                };
                let (reg, second, rm) = match (op.digit, op.reversed, from) {
                    (Some(d), ..) => (d, to, from),
                    (None, true, Rm::Register(from)) => (from, a.unwrap_or(0), Rm::Register(to)),
                    _ => (to, a.unwrap_or(0), from),
                };
                let behind = number.is_some() as usize;
                self.vector_op(op.map, op.prefix, op.wide, op.long, op.op, reg, second, rm, behind);
                self.out.extend(number);
            }
            I::CopyMany { .. } => self.out.extend([0xf3, 0xa4]),
            I::Call { target, note, .. } => {
                self.tidy();
                match target {
                    Target::Symbol(s) => {
                        self.out.push(0xe8);
                        self.relocate(Goes::Symbol(*s), 0, 0);
                    }
                    Target::Value(_) => {
                        let r = self.register(i, 0);
                        self.op(false, None, &[0xff], 2, Rm::Register(r), 0);
                    }
                }
                self.notes.extend(note.map(|n| (self.out.len(), n)));
            }
            I::Swap { add, width, at, .. } => {
                let (to, m) = (self.register(i, 0), self.memory(i, 1, at));
                if *add {
                    self.out.push(0xf0);
                    self.width_op_long(*width, 0xc0, 0xc1, to, m);
                } else {
                    // This one locks the memory by itself.
                    self.width_op(*width, 0x86, 0x87, to, m, 0);
                }
            }
            I::Exchange { width, at, .. } => {
                let (new, m) = (self.register(i, 2), self.memory(i, 3, at));
                self.out.push(0xf0);
                self.width_op_long(*width, 0xb0, 0xb1, new, m);
            }
            I::Round { how, double, .. } => {
                let (to, from) = (self.register(i, 0), self.register(i, 1));
                // The upper half comes from there too, so that it waits for nothing else.
                self.vex_map(3, P66, false, if *double { 0x0b } else { 0x0a }, to, from, Rm::Register(from), 1);
                self.out.push(*how);
            }
            I::Enter { .. } => {}
            I::Jump(to) => self.jumps.push((None, *to)),
            I::Branch { when, yes, no } => self.jumps.extend([(Some(*when), *yes), (None, *no)]),
            I::JumpTo { goals, .. } => {
                let r = self.register(i, 0);
                // lea r11, [rip + table]; movsxd r, [r11 + r * 4]; add r, r11; jmp r
                self.out.extend([0x4c, 0x8d, 0x1d]);
                self.table = Some((self.out.len(), goals.clone()));
                self.out.extend([0; 4]);
                let entry = Rm::Memory { base: R11.0, index: Some((r, 2)), offset: 0 };
                self.op(true, None, &[0x63], r, entry, 0);
                self.op(true, None, &[0x03], r, Rm::Register(R11.0), 0);
                self.op(false, None, &[0xff], 4, Rm::Register(r), 0);
            }
            I::Return { .. } => self.epilogue(),
            I::Trap(t) => {
                self.out.push(0xe8);
                self.relocate(Goes::Trap(*t), 0, 0);
            }
            I::Unreachable => self.out.extend([0x0f, 0x0b]),
        }
    }
    fn extend(&mut self, to: u8, from: Rm, width: Width, signed: Option<Width>) {
        let wide = signed == Some(Width::B8);
        let odd = |r: u8| (4..8).contains(&r);
        let always = width == Width::B1 && matches!(from, Rm::Register(r) if odd(r));
        match (width, signed) {
            (Width::B1, None) => self.op_rex(false, None, &[0x0f, 0xb6], to, from, 0, always),
            (Width::B2, None) => self.op(false, None, &[0x0f, 0xb7], to, from, 0),
            (Width::B1, Some(_)) => self.op_rex(wide, None, &[0x0f, 0xbe], to, from, 0, always),
            (Width::B2, Some(_)) => self.op(wide, None, &[0x0f, 0xbf], to, from, 0),
            (Width::B4, Some(Width::B8)) => self.op(true, None, &[0x63], to, from, 0),
            (Width::B4, _) => self.op(false, None, &[0x8b], to, from, 0),
            (Width::B8, _) => self.op(true, None, &[0x8b], to, from, 0),
        }
    }
}
/// Its number among those of its kind.
fn number(r: Register) -> u8 {
    r.0 & 15
}
fn is_float(r: Register) -> bool {
    r.0 >= 16
}
fn prefix(r: Real) -> Prefix {
    match r {
        Real::Single => F3,
        Real::Double => F2,
        Real::Whole | Real::Long => No,
    }
}
fn shift_number(s: Shift) -> u8 {
    s as u8
}

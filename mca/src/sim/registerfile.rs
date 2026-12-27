//! Ported to Rust and changed from LLVM 20.1.2, llvm/lib/MCA/HardwareUnits/RegisterFile.cpp.
//! Part of the LLVM Project, under the Apache License v2.0 with LLVM Exceptions, see LICENSE-LLVM.txt and NOTICE.
//! SPDX-License-Identifier: Apache-2.0 WITH LLVM-exception
//!
//! Renames registers: who made the value that a register has now, and are there enough physical registers.

use crate::model::{Model, RegisterKind, WriteKind};
use crate::registers::Reg;
use crate::sim::instruction::{ReadId, Seq, Window, WriteId};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Source {
    InFlight(usize),
    Retired { kind: Option<WriteKind> },
}

/// The last write to a register.
#[derive(Clone, Copy, PartialEq, Debug)]
struct WriteRef {
    seq: Seq,
    source: Source,
    /// The cycle in which it was written, once it was.
    written: u32,
}

impl WriteRef {
    fn id(self) -> Option<WriteId> {
        match self.source {
            Source::InFlight(index) => Some(WriteId { seq: self.seq, index }),
            Source::Retired { .. } => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct FileId(usize);

/// A result that takes the value of another register as it is.
struct Move {
    from: Reg,
    to: Reg,
    index: usize,
    clears_wholes: bool,
}

#[derive(Clone, Copy)]
struct Renaming {
    /// The file that it is in, if the model has one for it. Without one there are always enough.
    file: Option<FileId>,
    cost: u32,
    rename_as: Option<Reg>,
    /// After a move that was not executed: the register that has the value.
    alias: Option<Reg>,
    can_eliminate_moves: bool,
}

struct File {
    size: u32,
    used: u32,
    moves_per_cycle: Option<u32>,
    moves: u32,
    only_zeros_moved: bool,
}

pub struct RegisterFile {
    files: Vec<File>,
    writes: Vec<Option<WriteRef>>,
    renaming: Vec<Renaming>,
    zero: Vec<bool>,
    cycle: u32,
    /// How a move that is not executed is kept. In llvm-mca the target is another name of the source, and stays so when the
    /// source is written again: then who reads the target waits for that write. The processors have no such thing.
    moves: Moves,
}

pub enum Moves {
    AsInLlvm,
    /// The registers that got the value of another one.
    Copied(Vec<Reg>),
}

impl RegisterFile {
    pub fn new(model: &Model, moves: Moves) -> RegisterFile {
        let mut files = vec![];
        let unknown = Renaming { file: None, cost: 1, rename_as: None, alias: None, can_eliminate_moves: false };
        let mut renaming = vec![unknown; Reg::COUNT];
        for file in &model.register_files {
            let id = FileId(files.len());
            files.push(File {
                size: file.size,
                used: 0,
                moves_per_cycle: file.moves_per_cycle,
                moves: 0,
                only_zeros_moved: file.only_zeros_moved,
            });
            for class in &file.classes {
                for reg in class.kind.registers() {
                    let entry = &mut renaming[reg.index()];
                    entry.file = Some(id);
                    entry.cost = class.cost;
                    entry.rename_as = Some(reg);
                    entry.can_eliminate_moves = class.can_eliminate_moves;
                    // The flags are kept apart, so that a write to some does not wait for the others.
                    for part in reg.parts().filter(|_| class.kind != RegisterKind::Flags) {
                        let entry = &mut renaming[part.index()];
                        if entry.file.is_none() && entry.rename_as.is_none_or(|x| part.parts().any(|part| part == x)) {
                            entry.file = Some(id);
                            entry.cost = class.cost;
                            entry.rename_as = Some(reg);
                        }
                    }
                }
            }
        }
        RegisterFile {
            files,
            writes: vec![None; Reg::COUNT],
            renaming,
            zero: vec![false; Reg::COUNT],
            cycle: 0,
            moves,
        }
    }

    pub fn cycle_start(&mut self) {
        self.files.iter_mut().for_each(|x| x.moves = 0);
    }

    pub fn cycle_end(&mut self) {
        self.cycle += 1;
    }

    /// Where the register is kept, and whether as a part of another one.
    fn kept_in(&self, reg: Reg) -> (Reg, bool) {
        let whole = self.renaming[reg.index()].rename_as.unwrap_or(reg);
        (whole, whole != reg)
    }

    fn for_each_place(&mut self, reg: Reg, clears_wholes: bool, mut act: impl FnMut(&mut Option<WriteRef>)) {
        let (kept, _) = self.kept_in(reg);
        act(&mut self.writes[kept.index()]);
        kept.parts().for_each(|part| act(&mut self.writes[part.index()]));
        if clears_wholes {
            kept.wholes().for_each(|whole| act(&mut self.writes[whole.index()]));
        }
        if let Moves::Copied(copies) = &self.moves {
            copies.iter().for_each(|copy| act(&mut self.writes[copy.index()]));
        }
    }

    pub fn executed(&mut self, window: &Window, seq: Seq) {
        let instruction = window.get(seq);
        for (index, write) in instruction.what.writes.iter().enumerate() {
            if instruction.writes[index].is_eliminated {
                return;
            }
            let Some(reg) = write.register else { continue };
            let cycle = self.cycle;
            self.for_each_place(reg, write.clears_wholes, |place| {
                if let Some(last) = place.as_mut().filter(|x| x.id() == Some(WriteId { seq, index })) {
                    last.written = cycle;
                }
            });
        }
    }

    fn allocate(&mut self, reg: Reg) {
        let Renaming { file, cost, .. } = self.renaming[reg.index()];
        if let Some(FileId(file)) = file {
            self.files[file].used += cost;
        }
    }

    fn free(&mut self, reg: Reg) {
        let Renaming { file, cost, .. } = self.renaming[reg.index()];
        if let Some(FileId(file)) = file {
            self.files[file].used -= cost;
        }
    }

    pub fn add_write(&mut self, window: &mut Window, id: WriteId) {
        let what = window.get(id.seq).what.clone();
        let write = &what.writes[id.index];
        let Some(own) = write.register else { return };
        let state = window.write(id);
        let (is_zero, is_eliminated) = (state.is_zero, state.is_eliminated);
        let mut allocates = !is_zero && !is_eliminated;
        let (reg, is_part) = self.kept_in(own);
        if is_part && !write.clears_wholes {
            // The rest of the register stays, so it depends on the last write to it.
            allocates = false;
            if let Some(last) = self.writes[reg.index()].and_then(WriteRef::id).filter(|x| x.seq != id.seq) {
                window.add_partial(last, id);
            }
        }
        let zeroed = if write.clears_wholes { reg } else { own };
        self.zero[zeroed.index()] = is_zero;
        zeroed.parts().for_each(|part| self.zero[part.index()] = is_zero);
        if !is_eliminated {
            if let Some(other) = self.writes[reg.index()].and_then(WriteRef::id).filter(|x| x.seq == id.seq) {
                // Two results in one register: the slower one counts.
                if what.writes[other.index].latency > write.latency {
                    if allocates {
                        self.allocate(reg);
                    }
                    return;
                }
            }
            let this = Some(WriteRef { seq: id.seq, source: Source::InFlight(id.index), written: 0 });
            let wholes = reg.wholes().filter(|_| write.clears_wholes);
            for place in std::iter::once(reg).chain(reg.parts()).chain(wholes) {
                self.writes[place.index()] = this;
                self.renaming[place.index()].alias = None;
            }
            if allocates {
                self.allocate(reg);
            }
        }
        if write.clears_wholes {
            reg.wholes().for_each(|whole| self.zero[whole.index()] = is_zero);
        }
    }

    pub fn retire_write(&mut self, window: &Window, id: WriteId) {
        let write = &window.get(id.seq).what.writes[id.index];
        let state = window.write(id);
        let Some(reg) = write.register.filter(|_| !state.is_eliminated) else {
            return;
        };
        let (kept, is_part) = self.kept_in(reg);
        if !state.is_zero && (!is_part || write.clears_wholes) {
            self.free(kept);
        }
        self.for_each_place(reg, write.clears_wholes, |place| {
            if let Some(last) = place.as_mut().filter(|x| x.id() == Some(id)) {
                last.source = Source::Retired { kind: write.kind };
            }
        });
    }

    fn can_eliminate(&self, a_move: &Move, id: FileId) -> bool {
        let target = self.renaming[a_move.to.index()];
        let kept = target.rename_as.map(|x| self.renaming[x.index()]);
        self.renaming[a_move.from.index()].file == Some(id)
            && target.file == Some(id)
            && kept.is_some_and(|x| x.can_eliminate_moves)
            && (target.rename_as == Some(a_move.to) || a_move.clears_wholes)
            && (!self.files[id.0].only_zeros_moved || self.zero[a_move.from.index()])
    }

    /// A move, or an exchange, that only changes names.
    pub fn eliminate(&mut self, window: &mut Window, seq: Seq) -> bool {
        let what = window.get(seq).what.clone();
        if what.writes.len() != what.reads.len() || !matches!(what.writes.len(), 1 | 2) {
            return false;
        }
        let mut moves = vec![];
        for (read, (index, write)) in what.reads.iter().zip(what.writes.iter().enumerate().rev()) {
            let (Some(from), Some(to)) = (read.register, write.register) else {
                return false;
            };
            moves.push(Move { from, to, index, clears_wholes: write.clears_wholes });
        }
        let Some(id) = moves.first().and_then(|x| self.renaming[x.to.index()].file) else {
            return false;
        };
        let file = &self.files[id.0];
        let has_room = file.moves_per_cycle.is_none_or(|x| file.moves + moves.len() as u32 <= x);
        if !has_room || !moves.iter().all(|x| self.can_eliminate(x, id)) {
            return false;
        }
        for Move { from, to, index, clears_wholes } in moves {
            let (from_kept, _) = self.kept_in(from);
            let (to_kept, _) = self.kept_in(to);
            let source = self.renaming[from_kept.index()].alias.unwrap_or(from_kept);
            let places = || std::iter::once(to_kept).chain(to_kept.parts());
            match &mut self.moves {
                Moves::AsInLlvm => places().for_each(|x| self.renaming[x.index()].alias = Some(source)),
                Moves::Copied(copies) => {
                    let wholes = to_kept.wholes().filter(|_| clears_wholes);
                    for place in places().chain(wholes) {
                        self.writes[place.index()] = self.writes[from.index()];
                        if !copies.contains(&place) {
                            copies.push(place);
                        }
                    }
                }
            }
            let state = window.write_mut(WriteId { seq, index });
            if self.zero[from.index()] {
                state.is_zero = true;
            }
            state.eliminate();
            self.files[id.0].moves += 1;
        }
        true
    }

    pub fn add_read(&self, window: &mut Window, id: ReadId) {
        let what = window.get(id.seq).what.clone();
        let read = &what.reads[id.index];
        let Some(reg) = read.register.filter(|_| !read.is_independent) else {
            return;
        };
        let reg = self.renaming[reg.index()].alias.unwrap_or(reg);
        let mut waiting: Vec<WriteId> = vec![];
        let mut written: Vec<u32> = vec![];
        for place in std::iter::once(reg).chain(reg.parts()) {
            let Some(last) = self.writes[place.index()] else {
                continue;
            };
            match last.source {
                Source::InFlight(index) => {
                    let write = WriteId { seq: last.seq, index };
                    if !waiting.contains(&write) {
                        waiting.push(write);
                    }
                }
                Source::Retired { kind } => {
                    // A negative advance: it comes later than it was written.
                    let late = (-what.advance(read, kind)).max(0) as u32;
                    let elapsed = self.cycle - last.written;
                    if elapsed < late {
                        written.push(late - elapsed);
                    }
                }
            }
        }
        window.get_mut(id.seq).reads[id.index].depends_on(waiting.len() + written.len());
        for write in waiting {
            let kind = window.get(write.seq).what.writes[write.index].kind;
            window.add_reader(write, id, what.advance(read, kind));
        }
        for cycles in written {
            window.reader_started(id, cycles);
        }
    }

    /// There are registers for all that it writes.
    pub fn has_room(&self, registers: impl Iterator<Item = Reg>) -> bool {
        let mut needed = vec![0; self.files.len()];
        for reg in registers {
            let Renaming { file, cost, .. } = self.renaming[reg.index()];
            if let Some(FileId(file)) = file {
                needed[file] += cost;
            }
        }
        self.files
            .iter()
            .zip(needed)
            .all(|(file, needed)| needed == 0 || file.size >= file.used + needed.min(file.size))
    }
}

//! What a body owns: drops, flags of what may be gone, and what a panic drops.
//!
//! The reader says of each drop what is there. Where only a flag can tell, there is one here for the value and for each
//! part of it that is moved anywhere in the body.

use crate::ir::{self, left, Node, Op as Out, Path, Ref, Ty, NONE, N_TO, N_FROM, ST_LIVE, ST_DEAD};
use crate::lower::{moved, state_of, Pass, Res};
use crate::places::{Place, Spot, Way};
use crate::pointers::Access;
use crate::rows::{Form, RowId};
use crate::target::{no, Refused, Target};
use derust_body::code::{By, DropId, DropState, Inst, InstId, Op, Operand, PlaceId, Proj};
use rustc_hash::FxHashMap;

/// `Path::field` of a root: it is there from the start.
const THERE: u32 = 1;
/// `Path::field` of what is in a box.
const CONTENT: u32 = NONE - 1;

/// Which value a root path stands for.
#[derive(Clone, Copy, PartialEq)]
enum Root {
    Local(usize),
    Capture(usize),
}
#[derive(Default)]
pub(crate) struct Owned {
    /// Without a flag or a value that is partly gone there is nothing to keep track of.
    pub active: bool,
    roots: Vec<(Root, u32)>,
    /// By path: its type, its parts, and its flag or `NONE`.
    rows: Vec<RowId>,
    parts: Vec<Vec<u32>>,
    flags: Vec<u32>,
    /// The part of a path that a field is.
    by_field: FxHashMap<(u32, u32), u32>,
    /// By path: what a drop says of it, while that is looked at.
    told: Vec<Option<Is>>,
    /// By `DropId`, its node.
    nodes: Vec<Option<u32>>,
}

/// What is known of a path.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    There,
    Gone,
    Asked,
}
/// `Inst::x` and `b` of a drop.
type Left = (u16, u32);
const ALL: Left = (0, NONE);

impl<T: Target> Pass<'_, T> {
    // Paths.

    fn new_path(&mut self, parent: u32, field: u32, row: RowId) -> u32 {
        let ty = self.s.rows.row(row).ty;
        self.w.b.paths.push(Path { par: parent, fld: field, ty });
        let owned = &mut self.s.owned;
        owned.rows.push(row);
        owned.parts.push(Vec::new());
        owned.flags.push(NONE);
        owned.told.push(None);
        owned.rows.len() as u32 - 1
    }
    fn part_of(&mut self, path: u32, field: u32, row: RowId) -> u32 {
        if let Some(part) = self.s.owned.by_field.get(&(path, field)) {
            return *part;
        }
        let part = self.new_path(path, field, row);
        self.s.owned.parts[path as usize].push(part);
        self.s.owned.by_field.insert((path, field), part);
        part
    }
    /// The paths of a place: several for a run of elements, none if it is behind a reference. `only_known`: none
    /// either if nobody has asked for its root.
    fn paths_of(&mut self, id: PlaceId, only_known: bool) -> Res<Vec<u32>> {
        let named = self.code.places[id.index()];
        let n = named.local.index();
        let (root, done) = if self.is_own(n) {
            (Root::Local(n), 0)
        } else {
            let (capture, done) = self.captured(named)?;
            if self.fun.captures[capture].by != By::Move {
                return Ok(vec![]);
            }
            (Root::Capture(capture), done)
        };
        let mut path = match self.s.owned.roots.iter().find(|(other, _)| *other == root) {
            Some((_, path)) => *path,
            None if only_known => return Ok(vec![]),
            None => {
                let (row, there) = match root {
                    Root::Local(n) => {
                        let first = self.code.locals.iter().position(|local| local.owner == self.owner).unwrap_or(0);
                        (self.row_of(self.code.locals[n].ty.term())?, n < first + self.fun.params as usize)
                    }
                    Root::Capture(n) => {
                        let (_, closure) = self.env.ok_or(Refused::NoSuchCapture)?;
                        (self.s.rows.field(self.t, closure, 0, n as u32)?.row, true)
                    }
                };
                let path = self.new_path(NONE, if there { THERE } else { 0 }, row);
                self.s.owned.roots.push((root, path));
                path
            }
        };
        for at in named.from + done..named.from + named.len {
            let id = self.s.owned.rows[path as usize];
            let row = *self.s.rows.row(id);
            let (first, parts, part) = match self.code.projs[at as usize] {
                Proj::Deref if matches!(row.form, Form::Box { .. }) => (CONTENT, 1, self.s.rows.inner(self.t, id)?),
                Proj::Field { variant, field } => {
                    let part = self.s.rows.field(self.t, id, variant, field)?;
                    (part.number, 1, part.row)
                }
                Proj::At { index, from_end } if row.form == Form::Array => {
                    let n = if from_end { row.count - index } else { index };
                    (n, 1, self.s.rows.inner(self.t, id)?)
                }
                Proj::Sub { from, to } if row.form == Form::Array => {
                    (from, row.count - to - from, self.s.rows.inner(self.t, id)?)
                }
                _ => return Ok(vec![]),
            };
            // What needs no drop is never gone, as a `u8` that a `move` closure copies out of a value with a `Drop` of
            // its own. If it were a part here, only the parts of that value would be dropped.
            if !self.s.rows.row(part).drops {
                return Ok(vec![]);
            }
            if parts != 1 {
                return Ok((first..first + parts).map(|n| self.part_of(path, n, part)).collect());
            }
            path = self.part_of(path, first, part);
        }
        Ok(vec![path])
    }

    // Flags.

    /// Before anything is written: which values need a flag.
    pub fn find_flags(&mut self) -> Res<()> {
        let owned = &mut self.s.owned;
        owned.nodes.clear();
        owned.nodes.resize(self.fun.drops.len(), None);
        if !owned.active {
            return Ok(());
        }
        let drops = self.fun.insts.iter().filter(|x| x.op == Op::Drop);
        owned.roots.clear();
        owned.rows.clear();
        owned.parts.clear();
        owned.flags.clear();
        owned.by_field.clear();
        owned.told.clear();
        let mut asked = vec![];
        for node in &self.fun.drops {
            self.asked(node.place, node.state, node.parts, &mut asked)?;
        }
        for x in drops {
            self.asked(PlaceId(x.a), state_of(x.flags)?, (x.b, x.b + x.n as u32), &mut asked)?;
        }
        // Each part that is moved has a flag of its own, if the whole has one.
        let mut places = vec![];
        for x in &self.fun.insts {
            self.each_operand(*x, &mut |operand| places.extend(moved(operand)));
            if x.op == Op::Closure {
                let captures = &self.code.fns[x.a as usize].captures;
                places.extend(captures.iter().filter(|c| c.by == By::Move).map(|c| c.place));
            }
        }
        for place in places {
            self.paths_of(place, true)?;
        }
        let mut n = 0;
        while let Some(path) = asked.get(n).copied() {
            n += 1;
            asked.extend(&self.s.owned.parts[path as usize]);
            if self.s.owned.flags[path as usize] != NONE {
                continue;
            }
            let mut root = path;
            while self.w.b.paths[root as usize].par != NONE {
                root = self.w.b.paths[root as usize].par;
            }
            let there = self.w.b.paths[root as usize].fld == THERE;
            let ty = self.w.b.paths[path as usize].ty;
            let flag = self.w.new_local(ty, ir::MEM | ir::DFLAG);
            self.w.b.change_local(flag, |local| {
                (local.end, local.weight) = (ir::TO_THE_END, 1);
                local.starts = if there { ir::Starts::ON } else { ir::Starts::OFF };
            });
            self.s.owned.flags[path as usize] = flag;
            if !self.fun.rests.is_empty() && self.is_kept(root) {
                self.keeps_flag(flag, there)
            }
            // A flag that only a panic reads, and no instruction names, gets no place in the frame.
            self.w.raw(Out::DSET, u16::from(there), self.k.unit, flag, 0);
        }
        Ok(())
    }
    /// Is the value that this path begins with there while a coroutine rests?
    fn is_kept(&self, root: u32) -> bool {
        let of = self.s.owned.roots.iter().find(|(_, path)| *path == root);
        match of {
            Some((Root::Local(n), _)) => self.s.homes[*n].field.is_some(),
            Some((Root::Capture(_), _)) => true,
            None => false,
        }
    }
    fn asked(&mut self, place: PlaceId, state: DropState, parts: (u32, u32), asked: &mut Vec<u32>) -> Res<()> {
        match state {
            DropState::Flag => asked.extend(self.paths_of(place, false)?),
            DropState::Parts => {
                self.paths_of(place, false)?;
                for part in &self.fun.parts[parts.0 as usize..parts.1 as usize] {
                    let paths = self.paths_of(part.place, false)?;
                    if part.state == DropState::Flag {
                        asked.extend(paths);
                    }
                }
            }
            DropState::Full | DropState::Empty => {}
        }
        Ok(())
    }
    /// The value at this place is there from now on.
    #[inline]
    pub fn is_there(&mut self, place: PlaceId) -> Res<()> {
        if self.s.owned.active {
            self.tell_flags(place, true)
        } else {
            Ok(())
        }
    }
    /// It is gone.
    #[inline]
    pub fn is_moved(&mut self, place: PlaceId) -> Res<()> {
        if self.s.owned.active {
            self.tell_flags(place, false)
        } else {
            Ok(())
        }
    }
    #[inline(never)]
    fn tell_flags(&mut self, place: PlaceId, there: bool) -> Res<()> {
        let mut paths = self.paths_of(place, true)?;
        let mut flags = vec![];
        while let Some(path) = paths.pop() {
            paths.extend(&self.s.owned.parts[path as usize]);
            flags.extend(Some(self.s.owned.flags[path as usize]).filter(|flag| *flag != NONE));
        }
        if !self.s.states.flags.is_empty() {
            for flag in &flags {
                if let Some((_, field, _)) = self.s.states.flags.iter().find(|(kept, ..)| kept == flag).copied() {
                    self.keep_flag(field, there)?
                }
            }
        }
        let (a, b) = match flags[..] {
            [] => return Ok(()),
            [flag] => (flag, 0),
            _ => (self.w.b.extra.len() as u32, flags.len() as u32),
        };
        if b != 0 {
            self.w.b.extra.extend(flags);
        }
        self.w.raw(Out::DSET, u16::from(there), self.k.unit, a, b);
        Ok(())
    }

    // Drops.

    /// What is left of a value, as a `DROP` says it. `None`: nothing.
    fn left_of(&mut self, place: PlaceId, state: DropState, parts: (u32, u32)) -> Res<Option<Left>> {
        let mut told: Vec<(u32, Is)> = vec![];
        let is = match state {
            DropState::Empty => return Ok(None),
            DropState::Full => return Ok(Some(ALL)),
            DropState::Flag => Is::Asked,
            DropState::Parts => {
                for part in &self.fun.parts[parts.0 as usize..parts.1 as usize] {
                    let is = match part.state {
                        DropState::Full => Is::There,
                        DropState::Empty => Is::Gone,
                        DropState::Flag => Is::Asked,
                        DropState::Parts => return no(Refused::NoSuchKind),
                    };
                    told.extend(self.paths_of(part.place, false)?.into_iter().map(|path| (path, is)));
                }
                Is::There
            }
        };
        let Some(path) = self.paths_of(place, false)?.first().copied() else {
            return no(Refused::FlagBehindReference);
        };
        for (path, is) in &told {
            // The first that is said of a path holds.
            self.s.owned.told[*path as usize].get_or_insert(*is);
        }
        let mut list = vec![];
        self.walk(path, is, &mut list);
        for (path, _) in &told {
            self.s.owned.told[*path as usize] = None;
        }
        Ok(match list[..] {
            [(_, ST_DEAD)] => None,
            [(_, ST_LIVE)] => Some(ALL),
            [(_, flag)] => Some((left::IF_FLAG, flag)),
            _ => {
                let at = self.w.b.extra.len() as u32;
                self.w.b.extra.push(list.len() as u32);
                self.w.b.extra.extend(list.iter().flat_map(|(path, is)| [*path, *is]));
                Some((left::PARTS, at))
            }
        })
    }
    fn walk(&self, path: u32, is: Is, list: &mut Vec<(u32, u32)>) {
        let owned = &self.s.owned;
        let is = owned.told[path as usize].unwrap_or(is);
        let said = match is {
            Is::There => ST_LIVE,
            Is::Gone => ST_DEAD,
            Is::Asked => owned.flags[path as usize],
        };
        let first = list.len();
        list.push((path, said));
        for part in &owned.parts[path as usize] {
            // Without a flag nobody moves it, so it is as what it is in.
            if is != Is::Asked || owned.flags[*part as usize] != NONE {
                self.walk(*part, is, list);
            }
        }
        if is != Is::Asked && list[first..].iter().all(|(_, other)| *other == said) {
            list.truncate(first + 1);
        }
    }
    fn drop_one(&mut self, id: PlaceId, state: DropState, parts: (u32, u32)) -> Res<()> {
        let Some((x, b)) = self.left_of(id, state, parts)? else {
            return Ok(());
        };
        let place = self.place_for(id, Access::Value)?;
        let row = *self.s.rows.row(place.row);
        if !row.drops {
            return Ok(());
        }
        self.due_now()?;
        if let Some((ty, at, offset)) = self.dropped_as(place)? {
            let packed = if self.is_in_packed(id)? { left::UNALIGNED } else { 0 };
            self.w.drop_at(ty, at, offset, x | packed, b)
        }
        self.is_moved(id)
    }
    /// A parameter without a size, whose place the caller gave: a drop, and whoever unwinds, finds it by a value here.
    pub fn hold(&mut self, row: RowId, at: Ref, tail: Ref) {
        let row = *self.s.rows.row(row);
        if row.drops {
            let ty = self.t.held(row.ty);
            let held = self.w.new_memory(ty);
            self.w.store(self.k.usize_, held, 0, at);
            self.w.store(self.k.usize_, held, self.k.word_size(), tail);
            self.s.held.push((at, ty, held));
        }
    }
    /// What is dropped for the value at `place`: of which type, and where. `None`: it has no content.
    fn dropped_as(&mut self, place: Place) -> Res<Option<(Ty, Ref, u32)>> {
        Ok(match place.spot {
            Spot::At(at, offset) => Some((self.s.rows.row(place.row).ty, at, offset)),
            Spot::Long(at, _) => {
                let held = self.s.held.iter().find(|held| held.0 == at).ok_or(Refused::NotInMemory)?;
                Some((held.1, held.2, 0))
            }
            Spot::Nothing => None,
            Spot::Registers(_) => return no(Refused::NotInMemory),
        })
    }
    /// Is it part of something packed, so that it may lie at an address that is not aligned?
    fn is_in_packed(&mut self, id: PlaceId) -> Res<bool> {
        let place = self.code.places[id.index()];
        // The common case, without a look at any type.
        if !self.way_of(place).iter().any(|step| matches!(step, Proj::Field { .. })) {
            return Ok(false);
        }
        let mut row = self.row_of(self.code.locals[place.local.index()].ty.term())?;
        let mut packed = false;
        for at in place.from..place.from + place.len {
            row = match self.code.projs[at as usize] {
                Proj::Field { variant, field } => {
                    packed |= self.s.rows.row(row).packed.is_some();
                    self.s.rows.field(self.t, row, variant, field)?.row
                }
                Proj::Deref => {
                    packed = false;
                    self.s.rows.inner(self.t, row)?
                }
                Proj::Index(_) | Proj::At { .. } => self.s.rows.inner(self.t, row)?,
                Proj::Sub { .. } => row,
            };
        }
        Ok(packed)
    }
    /// `Op::Drop`. If the value makes room for the next one, that gets there also if the drop panics.
    pub fn drop_place(&mut self, x: Inst) -> Res<()> {
        let (place, parts) = (PlaceId(x.a), (x.b, x.b + x.n as u32));
        if self.w.unwinds
            && let Some(value) = self.fun.replacement(InstId::new(self.inst as usize))
        {
            self.wait_for(place, value)?;
        }
        self.drop_one(place, state_of(x.flags)?, parts)?;
        self.pinned = false;
        Ok(())
    }
    /// If the next drop panics, this value goes to `place`, and then the chain says what is dropped.
    fn wait_for(&mut self, place: PlaceId, value: Operand) -> Res<()> {
        let from = match moved(value) {
            Some(from) => self.place(from)?.spot,
            None => match self.operand(value)?.way {
                Way::Memory(at, offset) => Spot::At(at, offset),
                // A scalar that needs drop: today's bodies have none either.
                _ => return Ok(()),
            },
        };
        let from = match from {
            // The address of a constant is no local, where whoever unwinds looks for it.
            Spot::At(at, offset) if at.kind() == ir::Kind::Object => {
                let local = self.w.new_local(self.k.usize_, 0);
                self.w.set(local, at);
                Spot::At(Ref::local(local), offset)
            }
            from => from,
        };
        let to = self.place(place)?;
        let (Spot::At(from, before), Spot::At(at, offset)) = (from, to.spot) else {
            return Ok(());
        };
        self.due_now()?;
        let ty = self.s.rows.row(to.row).ty;
        let up = self.w.due;
        let node = Node { ty, p: at.0, off: offset, x: N_TO, b: NONE, up };
        let nodes = &mut self.w.b.nodes;
        nodes.push(node);
        nodes.push(Node { p: from.0, off: before, x: N_FROM, up: nodes.len() as u32 - 1, ..node });
        let top = nodes.len() as u32 - 1;
        self.set_due(top);
        self.pinned = true;
        Ok(())
    }
    /// The first `count` drops of a chain.
    pub fn leave(&mut self, mut chain: Option<DropId>, count: usize) -> Res<()> {
        for _ in 0..count {
            let Some(id) = chain else { break };
            let node = self.fun.drops[id.index()];
            chain = node.next;
            if self.w.unwinds {
                self.due_from(chain)?;
            }
            self.drop_one(node.place, node.state, node.parts)?;
        }
        Ok(())
    }

    // What a panic drops.

    /// The next instruction may panic: what is due then is that of the instruction that is written.
    #[inline]
    pub fn due_now(&mut self) -> Res<()> {
        if !self.w.unwinds || self.pinned {
            return Ok(());
        }
        // Where the body itself drops nothing, a value that waits for its place may have been due.
        if self.fun.unwind.is_empty() {
            return if self.w.due == NONE || self.is_leaving() { Ok(()) } else { self.due_from(None) };
        }
        if self.is_leaving() {
            return Ok(());
        }
        let (inst, unwind) = (self.inst, &self.fun.unwind);
        if self.s.order.moved || !self.fun.order.is_empty() {
            self.next_unwind = unwind.partition_point(|(from, _)| *from <= inst);
        }
        while unwind.get(self.next_unwind).is_some_and(|(from, _)| *from <= inst) {
            self.next_unwind += 1;
        }
        let chain = self.next_unwind.checked_sub(1).and_then(|n| unwind[n].1);
        self.due_from(chain)
    }
    /// A chain says itself what is due in each of its drops.
    fn is_leaving(&self) -> bool {
        // What the compiler writes itself may have no instructions.
        let inst = self.fun.insts.get(self.inst as usize);
        inst.is_some_and(|inst| matches!(inst.op, Op::Exit | Op::Return | Op::Yield))
    }
    fn due_from(&mut self, chain: Option<DropId>) -> Res<()> {
        if self.chain != Some(chain) {
            let node = self.node_of(chain)?;
            self.set_due(node);
            self.chain = Some(chain);
        }
        Ok(())
    }
    /// From here on a panic drops what this node says.
    pub fn set_due(&mut self, node: u32) {
        self.chain = None;
        self.w.due = node;
        self.w.keep_all_of(node);
    }
    /// The node for a place in a chain. It and what is behind it are made when they are first asked for.
    fn node_of(&mut self, chain: Option<DropId>) -> Res<u32> {
        // From the outer end, as each needs the number of the next.
        let mut wanted = vec![];
        let (mut next, mut up) = (chain, NONE);
        while let Some(id) = next {
            if let Some(node) = self.s.owned.nodes[id.index()] {
                up = node;
                break;
            }
            wanted.push(id);
            next = self.fun.drops[id.index()].next;
        }
        while let Some(id) = wanted.pop() {
            let node = self.fun.drops[id.index()];
            if let Some((x, b)) = self.left_of(node.place, node.state, node.parts)? {
                let place = self.place(node.place)?;
                let row = *self.s.rows.row(place.row);
                let is_there = row.drops && !matches!(place.spot, Spot::Registers(_));
                if let Some((ty, at, offset)) = if is_there { self.dropped_as(place)? } else { None } {
                    // A node serves all ways through the body, so its address is worked out before they part.
                    if at.kind() == ir::Kind::Result && at.n() >= self.entry {
                        return no(Refused::DropAtOpenAddress);
                    }
                    self.w.b.nodes.push(Node { ty, p: at.0, off: offset, x: x as u32, b, up });
                    up = self.w.b.nodes.len() as u32 - 1;
                }
            }
            self.s.owned.nodes[id.index()] = Some(up);
        }
        Ok(up)
    }

    /// What is called by value is dropped by the caller, unless the callee does it: a closure that can be called only
    /// once.
    pub fn owe_callee(&mut self, row: RowId, at: Ref) -> Res<()> {
        self.due_now()?;
        let up = self.w.due;
        let ty = self.s.rows.row(row).ty;
        self.w
            .b
            .nodes
            .push(Node { ty, p: at.0, off: 0, x: left::OF_CALLEE as u32, b: NONE, up });
        let top = self.w.b.nodes.len() as u32 - 1;
        self.set_due(top);
        self.pinned = true;
        Ok(())
    }
    pub fn drop_callee(&mut self, row: RowId, at: Ref) -> Res<()> {
        self.pinned = false;
        self.due_now()?;
        let ty = self.s.rows.row(row).ty;
        self.w.drop_at(ty, at, 0, left::OF_CALLEE, NONE);
        Ok(())
    }
}

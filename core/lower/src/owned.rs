//! What a body owns: drops, flags of what may be gone, and what a panic drops.
//!
//! The reader says of each drop what is there. Where only a flag can tell, there is one here for the value and for each
//! part of it that is moved anywhere in the body.

use crate::ir::{self, NONE, Node, Op as Out, Path, Ref, left};
use crate::lower::{Pass, Res, moved, state_of};
use crate::places::{Spot, Way};
use crate::rows::{Form, RowId};
use crate::target::{Refused, Target, no};
use derust_body::code::{By, DropId, DropState, Inst, Op, Operand, PlaceId, Proj};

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
    active: bool,
    roots: Vec<(Root, u32)>,
    /// By path: its type, its parts, and its flag or `NONE`.
    rows: Vec<RowId>,
    parts: Vec<Vec<u32>>,
    flags: Vec<u32>,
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
        self.s.w.b.paths.push(Path { parent, field, ty });
        let owned = &mut self.s.owned;
        owned.rows.push(row);
        owned.parts.push(Vec::new());
        owned.flags.push(NONE);
        owned.rows.len() as u32 - 1
    }
    fn part_of(&mut self, path: u32, field: u32, row: RowId) -> u32 {
        let of = &self.s.owned.parts[path as usize];
        if let Some(part) = of.iter().find(|part| self.s.w.b.paths[**part as usize].field == field) {
            return *part;
        }
        let part = self.new_path(path, field, row);
        self.s.owned.parts[path as usize].push(part);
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
                        let first = self.code.locals.iter().position(|local| local.owner == self.id).unwrap_or(0);
                        (self.row_of(self.code.locals[n].ty)?, n < first + self.fun.params as usize)
                    }
                    Root::Capture(n) => {
                        let (_, closure) = self.env.ok_or(Refused::Broken("a closure without captures"))?;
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
            (path) = match self.code.projs[at as usize] {
                Proj::Deref if matches!(row.form, Form::Box { .. }) => {
                    let content = self.s.rows.inner(self.t, id)?;
                    self.part_of(path, CONTENT, content)
                }
                Proj::Field { variant, field } => {
                    let part = self.s.rows.field(self.t, id, variant, field)?;
                    self.part_of(path, part.number, part.row)
                }
                Proj::At { index, from_end } if row.form == Form::Array => {
                    let element = self.s.rows.inner(self.t, id)?;
                    self.part_of(path, if from_end { row.count - index } else { index }, element)
                }
                Proj::Sub { from, to } if row.form == Form::Array => {
                    let element = self.s.rows.inner(self.t, id)?;
                    return Ok((from..row.count - to).map(|n| self.part_of(path, n, element)).collect());
                }
                _ => return Ok(vec![]),
            };
        }
        Ok(vec![path])
    }

    // Flags.

    /// Before anything is written: which values need a flag.
    pub fn find_flags(&mut self) -> Res<()> {
        let owned = &mut self.s.owned;
        owned.active = false;
        owned.nodes.clear();
        owned.nodes.resize(self.fun.drops.len(), None);
        let in_parts = |state: DropState| matches!(state, DropState::Flag | DropState::Parts);
        let drops = self.fun.insts.iter().filter(|x| x.op == Op::Drop);
        if !self.fun.drops.iter().any(|node| in_parts(node.state))
            && !drops.clone().any(|x| DropState::of_byte(x.flags).is_some_and(in_parts))
        {
            return Ok(());
        }
        owned.active = true;
        owned.roots.clear();
        owned.rows.clear();
        owned.parts.clear();
        owned.flags.clear();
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
            while self.s.w.b.paths[root as usize].parent != NONE {
                root = self.s.w.b.paths[root as usize].parent;
            }
            let there = self.s.w.b.paths[root as usize].field == THERE;
            let ty = self.s.w.b.paths[path as usize].ty;
            let flag = self.s.w.new_local(ty, ir::local::MEMORY | ir::local::DROP_FLAG);
            let local = &mut self.s.w.b.locals[flag as usize];
            (local.end, local.weight) = (ir::local::TO_THE_END, 1);
            local.starts = if there { ir::local::ON } else { ir::local::OFF };
            self.s.owned.flags[path as usize] = flag;
            // A flag that only a panic reads, and no instruction names, gets no place in the frame.
            self.s.w.raw(Out::DSET, there as u16, self.k.unit, flag, 0);
        }
        Ok(())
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
        if self.s.owned.active { self.tell_flags(place, true) } else { Ok(()) }
    }
    /// It is gone.
    #[inline]
    pub fn is_moved(&mut self, place: PlaceId) -> Res<()> {
        if self.s.owned.active { self.tell_flags(place, false) } else { Ok(()) }
    }
    #[inline(never)]
    fn tell_flags(&mut self, place: PlaceId, there: bool) -> Res<()> {
        let mut paths = self.paths_of(place, true)?;
        let mut flags = vec![];
        while let Some(path) = paths.pop() {
            paths.extend(&self.s.owned.parts[path as usize]);
            flags.extend(Some(self.s.owned.flags[path as usize]).filter(|flag| *flag != NONE));
        }
        let (a, b) = match flags[..] {
            [] => return Ok(()),
            [flag] => (flag, 0),
            _ => (self.s.w.b.extra.len() as u32, flags.len() as u32),
        };
        if b != 0 {
            self.s.w.b.extra.extend(flags);
        }
        self.s.w.raw(Out::DSET, there as u16, self.k.unit, a, b);
        Ok(())
    }

    // Drops.

    /// What is left of a value, as a `DROP` says it. `None`: nothing.
    fn left_of(&mut self, place: PlaceId, state: DropState, parts: (u32, u32)) -> Res<Option<Left>> {
        let mut told = vec![];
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
                        DropState::Parts => return no(Refused::Broken("parts of a part")),
                    };
                    told.extend(self.paths_of(part.place, false)?.into_iter().map(|path| (path, is)));
                }
                Is::There
            }
        };
        let Some(path) = self.paths_of(place, false)?.first().copied() else {
            return no(Refused::Broken("a flag for what is behind a reference"));
        };
        let mut list = vec![];
        self.walk(path, is, &told, &mut list);
        Ok(match list[..] {
            [(_, left::DEAD)] => None,
            [(_, left::LIVE)] => Some(ALL),
            [(_, flag)] => Some((left::IF_FLAG, flag)),
            _ => {
                let at = self.s.w.b.extra.len() as u32;
                self.s.w.b.extra.push(list.len() as u32);
                self.s.w.b.extra.extend(list.iter().flat_map(|(path, is)| [*path, *is]));
                Some((left::PARTS, at))
            }
        })
    }
    fn walk(&self, path: u32, is: Is, told: &[(u32, Is)], list: &mut Vec<(u32, u32)>) {
        let is = told.iter().find(|(other, _)| *other == path).map_or(is, |(_, is)| *is);
        let owned = &self.s.owned;
        let said = match is {
            Is::There => left::LIVE,
            Is::Gone => left::DEAD,
            Is::Asked => owned.flags[path as usize],
        };
        let first = list.len();
        list.push((path, said));
        for part in &owned.parts[path as usize] {
            // Without a flag nobody moves it, so it is as what it is in.
            if is != Is::Asked || owned.flags[*part as usize] != NONE {
                self.walk(*part, is, told, list);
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
        let place = self.place(id)?;
        let row = *self.s.rows.row(place.row);
        if !row.drops {
            return Ok(());
        }
        self.due_now()?;
        match place.spot {
            Spot::At(at, offset) => self.s.w.drop_at(row.ty, at, offset, x, b),
            Spot::Nothing => {}
            _ => return no(Refused::Broken("a drop of what is in no memory")),
        }
        self.is_moved(id)
    }
    /// `Op::Drop`. If the value makes room for the next one, that gets there also if the drop panics.
    pub fn drop_place(&mut self, x: Inst) -> Res<()> {
        let (place, parts) = (PlaceId(x.a), (x.b, x.b + x.n as u32));
        let next = self.fun.insts.get(self.inst as usize + 1).filter(|next| next.op == Op::Store && next.a == x.a);
        if let (Some(next), true) = (next, self.s.w.unwinds) {
            self.wait_for(place, Operand::of_bits(next.b))?;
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
        let to = self.place(place)?;
        let (Spot::At(from, before), Spot::At(at, offset)) = (from, to.spot) else {
            return Ok(());
        };
        self.due_now()?;
        let ty = self.s.rows.row(to.row).ty;
        let up = self.s.w.due;
        let node = Node { ty, at, offset, x: Node::TO, b: NONE, up };
        let nodes = &mut self.s.w.b.nodes;
        nodes.push(node);
        nodes.push(Node { at: from, offset: before, x: Node::FROM, up: nodes.len() as u32 - 1, ..node });
        let top = nodes.len() as u32 - 1;
        self.set_due(top);
        self.pinned = true;
        Ok(())
    }
    /// The drops of a chain, up to where `to` stands in it.
    pub fn leave(&mut self, mut chain: Option<DropId>, to: Option<DropId>) -> Res<()> {
        if chain == to {
            return Ok(());
        }
        while chain != to {
            let Some(id) = chain else {
                return no(Refused::Broken("a chain that does not get there"));
            };
            let node = self.fun.drops[id.index()];
            chain = node.next;
            if self.s.w.unwinds {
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
        if !self.s.w.unwinds || self.fun.unwind.is_empty() || self.pinned || self.is_leaving() {
            return Ok(());
        }
        let inst = self.inst;
        let behind = self.fun.unwind.partition_point(|(from, _)| *from <= inst);
        let chain = behind.checked_sub(1).and_then(|n| self.fun.unwind[n].1);
        self.due_from(chain)
    }
    /// A chain says itself what is due in each of its drops.
    fn is_leaving(&self) -> bool {
        matches!(self.fun.insts[self.inst as usize].op, Op::Exit | Op::Return)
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
        self.s.w.due = node;
        self.s.w.kept.clear();
        let mut next = node;
        while next != NONE {
            let Node { at, up, .. } = self.s.w.b.nodes[next as usize];
            if let Some(local) = self.s.w.findable(at) {
                self.s.w.kept.push(local);
            }
            next = up;
        }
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
                if let (Spot::At(at, offset), true) = (place.spot, row.drops) {
                    self.s.w.b.nodes.push(Node { ty: row.ty, at, offset, x: x as u32, b, up });
                    up = self.s.w.b.nodes.len() as u32 - 1;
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
        let up = self.s.w.due;
        let ty = self.s.rows.row(row).ty;
        self.s.w.b.nodes.push(Node { ty, at, offset: 0, x: left::OF_CALLEE as u32, b: NONE, up });
        let top = self.s.w.b.nodes.len() as u32 - 1;
        self.set_due(top);
        self.pinned = true;
        Ok(())
    }
    pub fn drop_callee(&mut self, row: RowId, at: Ref) -> Res<()> {
        self.pinned = false;
        self.due_now()?;
        let ty = self.s.rows.row(row).ty;
        self.s.w.drop_at(ty, at, 0, left::OF_CALLEE, NONE);
        Ok(())
    }
}

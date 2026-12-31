//! What a function does with places, step by step, in the order in which it runs. The only place that knows what an
//! instruction means for a borrow checker.
use derust_body::code::*;
use derust_body::told::{LiveScope, Tell};
use derust_body::types::Ty;

/// What is done with a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    /// Its value is copied, or something is asked of it: its variant, its length.
    Read,
    Move,
    Lend(Borrow),
    /// A closure borrows it.
    Capture(By),
    Write,
    Drop,
}

/// Where something stands.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Spot {
    /// A place in the text.
    Text(u32),
    /// A token of the body, by its number: if nothing better is known.
    Token(u32),
    /// Where the expression begins that this place stands for, or else that token. Most of them nobody asks for.
    Place(PlaceId, u32),
}
impl Spot {
    /// The same, once somebody wants to compare it.
    pub fn found(self, code: &Code) -> Spot {
        match self {
            Spot::Place(place, tok) => code.spot(place).map_or(Spot::Token(tok), Spot::Text),
            known => known,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Step {
    /// `way`: see `Code::way`.
    Do {
        how: How,
        place: Place,
        way: Option<PlaceId>,
    },
    /// A pattern is about it. The place in the text is that of the value.
    Look(Place, u32),
    Open(LiveScope),
    Close,
    Begin(LocalId, LiveScope),
    End(LocalId),
    /// What goes to this label goes on here.
    Label(LabelId),
    /// Goes there, or on.
    Jump(LabelId),
    /// Does not go on.
    Stop,
    /// The steps of this instruction come next.
    Runs(InstId),
    /// What comes next is not done by the instruction before: a value is taken from its place, to be used later.
    Apart,
    /// Something about a type with its lifetimes. Only with `Tells::All`.
    Type(Tell),
}

/// Calls that do not come back: those of the type `!`, and once it matters, these.
#[derive(Clone, Copy)]
pub struct Endless<'a> {
    pub never: Ty,
    pub calls: &'a [(ClosureId, InstId)],
}
impl Endless<'_> {
    fn has(self, code: &Code, f: &FnCode, inst: u32, ty: Ty) -> bool {
        let is_this =
            |(id, call): &(ClosureId, InstId)| call.index() == inst as usize && std::ptr::eq(&code.fns[id.index()], f);
        ty == self.never || self.calls.iter().any(is_this)
    }
}

/// `endless`: calls that do not come back.
///
/// A step has the spot in the text that it comes from.
pub fn each(endless: Endless, code: &Code, f: &FnCode, mut step: impl FnMut(Step, Spot)) {
    let taken = taken(code, f);
    let mut told = f.told.iter().peekable();
    let whole = [(0, f.insts.len() as u32)];
    let order = if f.order.is_empty() { &whole[..] } else { &f.order[..] };
    let mut ran = 0;
    for i in order.iter().flat_map(|(from, to)| *from..*to) {
        let tok = f.at[i as usize];
        while let Some((_, tell)) = told.next_if(|(at, _)| *at <= ran) {
            tell_step(code, &taken, tell, &mut |s| step(s, spot_of(s, tok)))
        }
        let inst = &f.insts[i as usize];
        step(Step::Runs(InstId::new(i as usize)), Spot::Token(tok));
        inst_steps(code, f, inst, &taken, &mut |s| {
            let spot = match inst.op {
                Op::Closure => Spot::Text(code.fns[inst.a as usize].begins),
                _ => spot_of(s, tok),
            };
            step(s, spot)
        });
        if inst.op == Op::Call && endless.has(code, f, i, inst.ty.term()) {
            step(Step::Stop, Spot::Token(tok))
        }
        ran += 1
    }
    let tok = f.at.last().copied().unwrap_or(0);
    for (_, tell) in told {
        tell_step(code, &taken, tell, &mut |s| step(s, spot_of(s, tok)))
    }
}

fn spot_of(step: Step, tok: u32) -> Spot {
    match step {
        Step::Do { way: Some(place), .. } => Spot::Place(place, tok),
        _ => Spot::Token(tok),
    }
}

/// The values of blocks, which are taken before the variables of the block end: `Tell::Taken`. With what is done with
/// them.
fn taken(code: &Code, f: &FnCode) -> Vec<(PlaceId, How)> {
    let places = f.told.iter().filter_map(|(_, tell)| {
        if let Tell::Taken(place) = tell {
            Some(*place)
        } else {
            None
        }
    });
    let mut taken: Vec<_> = places.map(|place| (place, How::Read)).collect();
    if !taken.is_empty() {
        for inst in &f.insts {
            code.each_operand(inst, |op| {
                if let Some((place, How::Move)) = used(op)
                    && let Some(known) = taken.iter_mut().find(|known| known.0 == place)
                {
                    known.1 = How::Move
                }
            })
        }
    }
    taken
}
fn used(op: Operand) -> Option<(PlaceId, How)> {
    match op.view() {
        _ if op == Operand::NOTHING => None,
        View::Copy(place) => Some((place, How::Read)),
        View::Move(place) => Some((place, How::Move)),
        View::Value(_) | View::Const(_) => None,
    }
}

fn tell_step(code: &Code, taken: &[(PlaceId, How)], tell: &Tell, step: &mut impl FnMut(Step)) {
    if let Tell::Read(_) | Tell::Taken(_) = tell {
        step(Step::Apart)
    }
    step(match *tell {
        Tell::Open(scope) => Step::Open(scope),
        Tell::Close(_) => Step::Close,
        Tell::Begin(local, scope) => Step::Begin(local, scope),
        Tell::End(local) => Step::End(local),
        Tell::Label(label) => Step::Label(label),
        Tell::Look(place, at) => Step::Look(place, at),
        Tell::Read(place) => Step::Do { how: How::Read, place, way: None },
        Tell::Taken(id) => {
            let how = taken.iter().find(|known| known.0 == id).map_or(How::Read, |known| known.1);
            do_(code, how, id)
        }
        // It may be gone.
        Tell::Mention(_)
        | Tell::Typed(..)
        | Tell::Valued(..)
        | Tell::ValuedAt(..)
        | Tell::Stated(_)
        | Tell::Result(_)
        | Tell::Named(..) => Step::Type(*tell),
    })
}
fn do_(code: &Code, how: How, id: PlaceId) -> Step {
    Step::Do { how, place: code.places[id.index()], way: Some(id) }
}

fn inst_steps(code: &Code, f: &FnCode, inst: &Inst, taken: &[(PlaceId, How)], step: &mut impl FnMut(Step)) {
    let Inst { op, flags, n, a, b, .. } = *inst;
    if op == Op::Bounds {
        step(do_(code, How::Read, PlaceId(a)))
    }
    code.each_operand(inst, |op| {
        if let Some((place, how)) = used(op)
            && !taken.iter().any(|known| known.0 == place)
        {
            step(do_(code, how, place))
        }
    });
    match op {
        Op::Borrow => {
            let kind = Borrow::of_byte(flags).expect("a kind of borrow");
            step(do_(code, How::Lend(kind), PlaceId(a)))
        }
        Op::Closure => {
            for capture in &code.fns[a as usize].captures {
                let how = match capture.by {
                    By::Move if capture.copies => How::Read,
                    By::Move => How::Move,
                    by => How::Capture(by),
                };
                step(do_(code, how, capture.place))
            }
        }
        Op::Variant | Op::Len => step(do_(code, How::Read, PlaceId(a))),
        Op::Store => step(do_(code, How::Write, PlaceId(a))),
        Op::Join => step(do_(code, How::Write, code.joins[a as usize].place)),
        Op::Drop => step(do_(code, How::Drop, PlaceId(a))),
        Op::Jump => {
            step(Step::Jump(LabelId(a)));
            step(Step::Stop)
        }
        // What is there while it rests is there afterwards: whoever drops it never comes back.
        Op::Yield => {
            let rest = &f.rests[b as usize];
            // The next call brings it.
            if let Some(place) = rest.takes {
                step(do_(code, How::Write, place))
            }
            step(Step::Jump(rest.to));
            step(Step::Stop)
        }
        Op::Exit => {
            step(Step::Jump(LabelId(b)));
            step(Step::Stop)
        }
        Op::Unless => step(Step::Jump(LabelId(b))),
        Op::Switch => {
            for (_, label) in &code.cases[b as usize..][..n as usize] {
                step(Step::Jump(*label))
            }
        }
        Op::Return | Op::Unreachable => step(Step::Stop),
        Op::Nop
        | Op::Use
        | Op::Bin
        | Op::Un
        | Op::Cast
        | Op::Coerce
        | Op::Make
        | Op::Repeat
        | Op::Call
        | Op::Bounds
        | Op::Format => {}
    }
}

//! Calls of our own convention and of that of C, as far as only general registers have a part in it.
use super::{
    translate::{behind, holds, there, Held, Res, Translator},
    NotYet,
};
use crate::{cabi, cg::*, glob::*, ir::*, places::*};
use derust_opt::func::{Callee, Effect, Place, Pure, Type, Unary, Value};

/// Are its parameters and its result numbers and addresses in general registers or on the stack?
pub fn only_numbers(s: &cabi::CSig) -> Res<()> {
    let is_number = |p: &cabi::Pass| match p.by {
        cabi::By::None | cabi::By::Ref => true,
        cabi::By::Val => p.lay.kind & FL == 0,
        _ => false,
    };
    // Those that lie on the stack are 8 bytes apart there, as ours are.
    if s.args.iter().chain([&s.ret]).all(is_number) {
        Ok(())
    } else {
        Err(NotYet("floats or aggregates in registers, for C"))
    }
}
/// Which code a call goes to.
struct Goal {
    target: CodeRef,
    /// The operand with the vtable: an operand, or an address and an offset with a load kind.
    table: Option<(Ref, i32, u8)>,
    /// A fn pointer, and through how many loads it is found.
    pointer: Option<(Ref, u32)>,
    /// The first argument has its vtable behind it.
    is_held: bool,
}

impl<I: Send + Sync> Translator<'_, I>
where
    Cg<I>: Emit,
{
    /// `Reloc::target` for a call of `target`: what is not in the program goes through a stub. With the kind of a small result
    /// that comes from C.
    pub fn refer(&self, target: CodeRef) -> (u32, u8) {
        let g = self.g;
        let Some((n, f)) = target.as_fn().map(|n| (n, &g.fns[n as usize])).filter(|(_, f)| f.body == 0) else {
            return (target.bits(), 0);
        };
        let soft = f.cabi
            && crate::inside()
            && g.in_core(f.module)
            && matches!(g.name(g.modules[f.module as usize].name), "soft_" | "cmp_");
        let has_slot = !soft
            && if f.import & crate::attr::OWN == 0 || g.win.no != 0 {
                f.cabi || !crate::inside()
            } else {
                n < g.base.fns && g.slotted(n)
            };
        let kind = if f.ret == t::NEVER {
            0
        } else {
            g.layout(g.inner(f.ret)).kind
        };
        let to = if has_slot {
            RelocTarget::Address(target).bits()
        } else {
            target.bits()
        };
        (to, if kind & 3 < 2 { kind } else { 0 })
    }
    pub fn call_glue(&mut self, target: CodeRef, p: Place) {
        let v = self.address(p);
        let (to, _) = self.refer(target);
        let callee = Callee::Symbol(self.symbol(to));
        self.step(Effect::Call { callee, arguments: vec![v], room: None, results: vec![], note: None });
    }
    /// Has the fn that is called a body in Rust?
    fn has_body(&self, c: u32) -> bool {
        let f = if c & GENF == 0 {
            c
        } else {
            self.b.gcalls[(c & !GENF) as usize].0
        };
        self.g.fns[f as usize].body != 0 && self.g.name(self.g.fns[f as usize].name) != "asm_"
    }
    /// Does the place of call `i` of `target` have to be told?
    fn tells(&self, i: usize, target: CodeRef) -> bool {
        let g = self.g;
        match self.told(i) {
            None => false,
            Some(pn::MAY) => {
                let f = target.as_fn().or_else(|| target.as_instance().map(|i| g.told_of(i)));
                f.is_some_and(|f| f & CLOF == 0 && g.fns[f as usize].track)
            }
            Some(_) => true,
        }
    }
    /// A routine of the runtime that is one instruction.
    fn short_routine(&mut self, i: usize) -> bool {
        use crate::routines::*;
        let (ins, b) = (self.b.insts[i], self.b);
        if ins.a & GENF == 0 {
            return false;
        }
        let f = b.gcalls[(ins.a & !GENF) as usize].0;
        if !(FRT..NBF).contains(&f) {
            return false;
        }
        let o = match f - FRT {
            FLOOR => Unary::Floor,
            CEIL => Unary::Ceil,
            TRUNC => Unary::CutOff,
            RINT => Unary::Nearest,
            _ => return false,
        };
        let v = self.value(b.extra[ins.b as usize + 2], Type::F64);
        let v = self.pure(Pure::Unary(o, v));
        self.set(i, Held::Value(v));
        true
    }
    /// The operands of call `i`, a value that is an aggregate by its address, a fat pointer as two.
    fn flatten(&mut self, i: usize) {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        let x = ins.b as usize;
        let n = (b.extra[x] & NARGS) as usize;
        let fl = &mut self.cg.fl;
        fl.clear();
        for j in 0..n {
            let a = b.extra[x + 2 + j];
            let t = if ins.op == op::CALLG {
                b.extra[x + 2 + n + j]
            } else {
                NONE
            };
            if t == NONE {
                fl.push((a, 0, 0));
                continue;
            }
            let t = g.inner(res(g, b.ltres, t));
            if mods(t) != 0 && g.is_fat(t) {
                fl.push((a, 0, KPTR));
                fl.push((a, 8, KPTR));
            } else {
                let k = g.layout(t).kind;
                if k != 0 || !g.is_unit(t) {
                    fl.push((a, 0, k));
                }
            }
        }
    }
    fn callee(&mut self, i: usize) -> Goal {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        let target = if ins.a & GENF == 0 {
            g.called(ins.a)
        } else {
            self.cg.gcallee(g, b, ins.a)
        };
        let mut goal = Goal { target, table: None, pointer: None, is_held: target.in_struct() };
        if target.is_virtual() && !goal.is_held {
            // The receiver arrives as an address. The other word of it says where the vtable is.
            goal.table = Some(self.cg.fl.remove(1));
        }
        goal
    }
    /// The address to call, if it is not known which code it is. `me`: the first argument.
    fn code_at(&mut self, goal: &Goal, me: Option<Value>) -> Option<Value> {
        let slot = |g: &Goal| (g.target.slot_number() * 8) as i32;
        if let Some((r, at, k)) = goal.table {
            let table = if k == 0 {
                self.value(r, Type::I64)
            } else {
                let p = behind(self.place(r), at);
                self.load(KPTR, p)
            };
            return Some(self.load(KPTR, behind(there(table), slot(goal))));
        }
        if goal.is_held {
            let table = self.load(KPTR, behind(there(me?), 8));
            return Some(self.load(KPTR, behind(there(table), slot(goal))));
        }
        let (r, loads) = goal.pointer?;
        let mut v = self.value(r, Type::I64);
        for _ in 0..loads {
            v = self.load(KPTR, there(v));
        }
        Some(v)
    }
    /// A flattened operand; `want`: the type it has for C.
    fn operand(&mut self, (r, at, k): (Ref, i32, u8), want: Option<Type>) -> Value {
        let v = if k != 0 {
            let p = behind(self.place(r), at);
            self.load(k, p)
        } else if let Some(t) = want {
            self.value(r, t)
        } else {
            let v = self.get(r);
            self.plain(v)
        };
        want.map_or(v, |t| self.turn(v, t))
    }
    pub fn call(&mut self, i: usize) -> Res<()> {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        let x = ins.b as usize;
        if self.short_routine(i) {
            return Ok(());
        }
        // Those with a body do the same with other instructions: a call like others.
        if b.extra[x] & SIMDC != 0 && !self.has_body(ins.a) {
            return Err(NotYet("an instruction for vectors"));
        }
        self.flatten(i);
        let sret = b.extra[x + 1];
        let is_typed = ins.op == op::CALLG;
        let rt = if is_typed { g.inner(res(g, b.ltres, ins.ty)) } else { 0 };
        let is_value = ins.a & GENF != 0 && b.gcalls[(ins.a & !GENF) as usize].0.wrapping_sub(FCALL) <= FPTR - FCALL;
        let mut signature = None;
        let mut loads = 0;
        let goal = if is_typed && is_value {
            let (code, pointer, more) = self.cg.call_val(g, b, ins.a);
            signature = self.cg.csig.take();
            loads = more;
            let pointer = Some(pointer).filter(|p| p.0 != NOREF);
            let target = if code != CodeRef::NONE || pointer.is_some() {
                code
            } else {
                self.cg.gcallee(g, b, ins.a)
            };
            let mut goal = Goal { target, table: None, pointer, is_held: target.in_struct() };
            if pointer.is_none() && target.is_virtual() && !goal.is_held {
                goal.table = Some(self.cg.fl.remove(1));
            }
            goal
        } else if is_typed && b.extra[x] & CCALL != 0 {
            signature = Some(cabi::callee(g, b, ins.a));
            let goal = self.callee(i);
            if goal.target.is_virtual() {
                return Err(NotYet("a virtual call of a fn for C"));
            }
            goal
        } else {
            self.callee(i)
        };
        let note = self.tells(i, goal.target).then(|| self.note(i as u32));
        if let Some(s) = signature {
            return self.call_c(i, &s, &goal, rt, note);
        }
        let fl = std::mem::take(&mut self.cg.fl);
        let mut arguments: Vec<Value> = fl.iter().map(|o| self.operand(*o, None)).collect();
        self.cg.fl = fl;
        for _ in 0..loads {
            arguments[0] = self.load(KPTR, there(arguments[0]));
        }
        let code = self.code_at(&goal, arguments.first().copied());
        // The class of the result.
        let is_generic = b.extra[x] & GRET != 0;
        let is_fat = mods(rt) != 0 && g.is_fat(rt);
        let registers = if is_generic {
            match () {
                _ if is_fat => 2,
                _ if rt != t::NEVER && g.layout(rt).kind != 0 => 1,
                _ => 0,
            }
        } else if sret != NOREF {
            0
        } else if b.insts.get(i + 1).is_some_and(|n| n.op == op::RET2) {
            2
        } else {
            (ins.uses != 0) as usize
        };
        let kind = match () {
            _ if is_generic && is_fat => KPTR,
            _ if is_generic => g.layout(rt).kind,
            _ => self.cg.k(g, b, ins.ty),
        };
        let kind = if kind == 0 { KPTR } else { kind };
        let results = [holds(kind), Type::I64][..registers].to_vec();
        let room = if sret != NOREF && registers == 0 {
            let p = self.place(sret);
            Some(self.address(p))
        } else {
            None
        };
        let (callee, small) = match code {
            Some(v) => (Callee::Address(v), 0),
            None => {
                let (to, small) = self.refer(goal.target);
                (Callee::Symbol(self.symbol(to)), small)
            }
        };
        let r = self.step(Effect::Call { callee, arguments, room, results, note });
        let Some(&v) = r.first() else { return Ok(()) };
        let v = if small != 0 { self.extend(v, small) } else { v };
        if is_generic {
            if sret != NOREF {
                let p = self.place(sret);
                self.store(kind, v, p);
                if is_fat {
                    self.store(KPTR, r[1], behind(p, 8));
                }
            }
            return Ok(());
        }
        self.second = r.get(1).copied();
        self.set(i, Held::Value(v));
        Ok(())
    }
    fn call_c(
        &mut self,
        i: usize,
        (parameters, ret, fixed, is_windows): &cabi::CFn,
        goal: &Goal,
        rt: Ty,
        note: Option<derust_opt::func::Note>,
    ) -> Res<()> {
        let (g, b) = (self.g, self.b);
        let ins = b.insts[i];
        if *is_windows {
            return Err(NotYet("a call as on Windows"));
        }
        let c = cabi::classify_v(g, parameters, *ret, *fixed);
        only_numbers(&c)?;
        let sret = b.extra[ins.b as usize + 1];
        let mut arguments = vec![];
        if c.ret.by == cabi::By::Ref {
            if sret == NOREF {
                return Err(NotYet("a result of C that goes nowhere"));
            }
            let p = self.place(sret);
            arguments.push(self.address(p));
        }
        let fl = std::mem::take(&mut self.cg.fl);
        let mut operands = fl.iter().copied();
        for (a, t) in c.args.iter().zip(parameters) {
            let t = g.inner(*t);
            if g.is_unit(t) {
                continue;
            }
            let mut operand = operands.next().ok_or(NotYet("a call of C with other operands"))?;
            if operand.2 != 0 && g.is_fat(t) {
                operands.next();
                operand.2 = 0;
            }
            match a.by {
                cabi::By::None => {}
                cabi::By::Ref => arguments.push(self.operand(operand, Some(Type::I64))),
                _ => arguments.push(self.operand(operand, Some(holds(a.lay.kind)))),
            }
        }
        self.cg.fl = fl;
        let kind = c.ret.lay.kind;
        let results = if c.ret.by == cabi::By::Val && rt != t::NEVER {
            vec![holds(kind)]
        } else {
            vec![]
        };
        let callee = match self.code_at(goal, None) {
            Some(v) => Callee::Address(v),
            None => {
                let (to, _) = self.refer(goal.target);
                Callee::Symbol(self.symbol(to))
            }
        };
        // How many vector registers a call with `...` uses is in al, where our own convention has the address of a result.
        let room = (*fixed != NONE).then(|| self.number(Type::I64, 0));
        let r = self.step(Effect::Call { callee, arguments, room, results, note });
        let Some(&v) = r.first() else { return Ok(()) };
        let v = self.extend(v, kind);
        if b.extra[ins.b as usize] & GRET == 0 {
            self.set(i, Held::Value(v));
        } else if sret != NOREF {
            let p = self.place(sret);
            self.store(kind, v, p);
        }
        Ok(())
    }
}

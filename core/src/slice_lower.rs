//! TRIAL 0h: `core/lower` in the place of the translation of 0e: what it asks, answered from today's tables, and its
//! instructions in today's lists. A door over today's tables will answer most of this (step 2).
use super::slice::{no, Clos, Of};
use super::slice_names::Here;
use super::slice_types::{Items, Params, Types};
use super::*;
use crate::layouts::Is;
use crate::places::pn;
use derust_lower::ir as li;
use derust_lower::{
    CallBy as By, Callee, Class, Constants, Field, Form, FormatArg, Intrinsic, Known, Lowerer, Overflow, Passing,
    Refused, Routine, Row, Target, Tells, Variant, Wanted,
};
use derust_run_world::body::code as lc;
use derust_run_world::body::items::{self as items_of, Container};
use derust_run_world::body::token::{Literal, Symbol};
use derust_run_world::solver::ids;
use derust_run_world::solver::items::ParamKind;
use derust_run_world::solver::term::Term as T;
use derust_run_world::body::door::Door;
use std::cell::Cell;
use std::collections::HashMap;

#[path = "../lower/trial/timed.rs"]
mod timed;

thread_local! {
    /// What `Refused::Type` stands for.
    static WHY: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    static LAYOUTS: Cell<(u64, u64)> = const { Cell::new((0, 0)) };
    static LOWERER: Cell<Option<Lowerer<InToday>>> = const { Cell::new(None) };
}

struct Asked<'a, 'g> {
    fx: &'a mut Fx<'g>,
    w: &'g G,
    body: &'a items_of::Body,
    clos: Vec<Clos>,
    by_item: HashMap<ids::ClosureId, Ty>,
}
type Res<X> = Result<X, Refused>;
fn other(why: String) -> Refused {
    WHY.set(why);
    Refused::Type
}
fn out(ty: Ty) -> li::Ty {
    li::Ty(ty.bits())
}
fn back(ty: li::Ty) -> Ty {
    Ty::of_bits(ty.0)
}
/// In the order of `Routine`.
const ROUTINES: [(Routine, u32); Routine::COUNT] = {
    use crate::routines::*;
    [
        (Routine::FloatRemainder, FMOD),
        (Routine::Multiply, MULU),
        (Routine::MultiplySigned, MULI),
        (Routine::Divide, DIVU),
        (Routine::DivideSigned, DIVI),
        (Routine::Remainder, REMU),
        (Routine::RemainderSigned, REMI),
        (Routine::ShiftLeft, SHL),
        (Routine::ShiftRight, SHR),
        (Routine::ShiftRightSigned, SAR),
        (Routine::ToDouble, U2D),
        (Routine::SignedToDouble, I2D),
        (Routine::ToSingle, U2S),
        (Routine::SignedToSingle, I2S),
        (Routine::DoubleTo, D2U),
        (Routine::DoubleToSigned, D2I),
    ]
};
const _: () = {
    let mut n = 0;
    while n < ROUTINES.len() {
        assert!(ROUTINES[n].0 as usize == n);
        n += 1;
    }
};
/// Kinds of scalars that take more than one load.
const ODD: u8 = crate::layouts::BOTHW | crate::layouts::MIXW;

impl<'g> Asked<'_, 'g> {
    fn here(&mut self) -> Here<'_, 'g> {
        Here { fx: self.fx, clos: &self.by_item }
    }
    fn callee_of(&self, f: FnId) -> Res<Callee> {
        let g = self.fx.g;
        let fun = &g.fns[f];
        if fun.cabi || fun.vari {
            WHY.set(g.name(fun.name).into());
            return Err(Refused::ForeignFn);
        }
        if fun.intr != 0 && !fun.has_body() {
            if let Some(same) = fun.code.same().filter(|_| fun.intr == crate::builtin::intr::TWIN) {
                return Ok(Callee { takes_result: true, ..self.callee_of(same)? });
            }
            // Its name leads to the body that core gives it here.
            let def = g.names.get(fun.module, fun.name).val;
            let body = (dk(def) == d::FN).then(|| FnId::of(def)).filter(|b| *b != f);
            let body = body.filter(|b| g.fns[*b].has_body() && g.fns[*b].np == fun.np);
            let intrinsic = self.intrinsic_of(fun.intr);
            let Some(body) = body else {
                WHY.set(g.name(fun.name).into());
                intrinsic.ok_or(Refused::Intrinsic)?;
                let (number, generic) = (f.bits(), fun.np != 0);
                let is_clone = false;
                return Ok(Callee {
                    number,
                    generic,
                    is_clone,
                    told: None,
                    intrinsic,
                    has_body: false,
                    takes_result: false,
                });
            };
            return self.callee_of(body);
        }
        let told = if !g.loud || !fun.track && fun.home.as_trait().is_none() {
            None
        } else {
            Some(if fun.track {
                li::told::CALL
            } else {
                li::told::MAYBE_CALL
            })
        };
        Ok(Callee {
            number: f.bits(),
            generic: fun.np != 0,
            is_clone: f == g.traits[CLONE].f0,
            told,
            intrinsic: self.intrinsic_of(fun.intr),
            has_body: true,
            takes_result: false,
        })
    }
    /// Those of which `core/lower` knows the instructions.
    fn intrinsic_of(&self, number: u8) -> Option<Intrinsic> {
        use crate::builtin::intr;
        Some(match number {
            intr::SIZE | intr::ALIGN | intr::NEEDS_DROP => Intrinsic::Asks(number as u32),
            intr::TRANSMUTE => Intrinsic::Transmute,
            intr::DISCR => Intrinsic::Discriminant,
            intr::READ => Intrinsic::Read,
            intr::OFFSET => Intrinsic::Offset,
            intr::WADD..=intr::UMUL => {
                Intrinsic::Wraps([li::Op::WADD, li::Op::WSUB, li::Op::WMUL][(number - intr::WADD) as usize % 3])
            }
            intr::HALT => Intrinsic::Stop,
            intr::NOWHERE => Intrinsic::Nowhere,
            _ => return None,
        })
    }
    /// The value of a constant that lies in an object: that of a wide number may help the operators.
    fn object_or_wide(&self, object: u32, offset: u32, ty: li::Ty) -> Constants {
        let is_wide = matches!(back(ty), t::I128 | t::U128);
        let of = self.fx.g.ob(object as usize);
        match (of.number(offset, 8), of.number(offset + 8, 8)) {
            (Some(low), Some(high)) if is_wide && of.cst => Constants::Wide(low as u128 | (high as u128) << 64),
            _ => Constants::Object(object, offset),
        }
    }
    fn closure_of(&self, ty: Ty) -> Option<&Clos> {
        self.clos.iter().skip(1).find(|c| c.ty == ty)
    }
}
const _: () = assert!(Starts::OFF.bits() == li::local::OFF && Starts::ON.bits() == li::local::ON);
/// Instructions and locals as the compiler has them.
struct InToday;
impl li::Shape for InToday {
    type Inst = Inst;
    type Local = Local;
}
impl From<li::Inst> for Inst {
    #[inline]
    fn from(i: li::Inst) -> Inst {
        Inst { op: OpByte::from_bits(i.op.0 as u32), uses: i.uses, x: Mode::of_bits(i.x), ty: back(i.ty), a: i.a, b: i.b }
    }
}
impl From<Inst> for li::Inst {
    #[inline]
    fn from(i: Inst) -> li::Inst {
        li::Inst { op: li::OpByte(i.op.bits()), uses: i.uses, x: i.x.0, ty: out(i.ty), a: i.a, b: i.b }
    }
}
impl From<li::Local> for Local {
    #[inline]
    fn from(l: li::Local) -> Local {
        Local {
            ty: back(l.ty),
            start: l.start,
            end: l.end,
            weight: l.weight,
            call_s: l.call_s,
            call_e: l.call_e,
            last_mod: l.last_mod,
            loopid: l.loopid,
            depth: l.depth,
            flags: l.flags,
            starts: Starts::from_bits(l.starts),
            // Taken away again by `taken`.
            gap: [l.held],
        }
    }
}
impl From<Local> for li::Local {
    #[inline]
    fn from(l: Local) -> li::Local {
        li::Local {
            ty: out(l.ty),
            start: l.start,
            end: l.end,
            weight: l.weight,
            call_s: l.call_s,
            call_e: l.call_e,
            last_mod: l.last_mod,
            loopid: l.loopid,
            depth: l.depth,
            flags: l.flags,
            starts: l.starts.bits(),
            held: l.gap[0],
        }
    }
}
impl Target for Asked<'_, '_> {
    type Shape = InToday;
    fn known(&self) -> Known {
        let ints = [0, 1, 2, 3].map(|n| out(t::U8.nth(n)));
        let signed = [0, 1, 2, 3].map(|n| out(t::I8.nth(n)));
        Known {
            unit: out(t::UNIT),
            never: out(t::NEVER),
            bool_: out(t::BOOL),
            usize_: out(t::USIZE),
            isize_: out(t::ISIZE),
            floats: [out(t::F32), out(t::F64)],
            ints: [ints[0], ints[1], ints[2], ints[3], signed[0], signed[1], signed[2], signed[3]],
            call_value: FCALL.bits(),
            call_pointer: FPTR.bits(),
            clone: FCLONE.bits(),
            const_param: crate::ceval::CPAR.bits(),
            const_param_words: [crate::ceval::CPAR_LO.bits(), crate::ceval::CPAR_HI.bits()],
            wide: out(t::U128),
            routines: std::array::from_fn(|n| FRT.nth(ROUTINES[n].1).bits()),
            asks_overflow: crate::builtin::intr::OFLOW as u32,
            asks_size: crate::builtin::intr::SIZE as u32,
            call_by: [CallBy::FnOnce, CallBy::FnMut, CallBy::Fn].map(|by| out(by.tag())),
        }
    }
    fn ty(&mut self, term: T, params: &[ParamKind]) -> Res<Option<li::Ty>> {
        let mut types = Types::new(derust_run_world::solver::items::Items::terms(self.w), Params::of(params));
        let list = types.args(&mut self.here(), &[term]).map_err(other)?;
        Ok(list.first().map(|ty| out(*ty)))
    }
    fn row(&mut self, ty: li::Ty) -> Res<Row> {
        let (g, ty) = (self.fx.g, back(ty));
        let fx = &*self.fx;
        // A constant argument stands among types, but nothing is of it.
        if mods(ty) == 0 && matches!(g.itself(ty), Some(Tk::Val(..))) {
            return Ok(Row {
                ty: out(ty),
                form: Form::Other,
                class: Class::Unit,
                scalar: 0,
                passing: Passing::Nothing,
                laid: false,
                packed: false,
                drops: false,
                count: 0,
            });
        }
        if *super::slice::SUM {
            super::slice::part(9, 1);
            super::slice::TYPES.lock().unwrap().get_or_insert_default().insert(ty.bits());
        }
        let class = match fx.cls(ty) {
            Cls::Unit => Class::Unit,
            Cls::Scalar => Class::One,
            Cls::Fat => Class::Two,
            Cls::Agg => Class::Memory,
        };
        let (mut laid, mut count) = (fx.conc(ty), 0);
        let mut packed = false;
        let form = if mods(ty) != 0 {
            Form::Pointer
        } else {
            match g.itself(ty) {
                Some(Tk::Array(_, n)) => {
                    count = n.bits();
                    if n.number().is_some() {
                        Form::Array
                    } else {
                        Form::OpenArray
                    }
                }
                Some(Tk::Slice(_)) => Form::Slice,
                Some(Tk::Tuple(..)) => Form::Fields,
                Some(Tk::FnDef(..)) => Form::FnName,
                Some(Tk::FnPtr(..)) => Form::FnPointer,
                Some(Tk::Closure(..)) => {
                    laid = false;
                    Form::Closure
                }
                _ if fx.is_param(ty) => Form::Param,
                _ if matches!(ty, t::I128 | t::U128) => Form::Wide { signed: ty == t::I128 },
                _ if matches!(ty, t::F16 | t::F128) => Form::SoftFloat,
                _ if g.no_size(ty) => Form::Unsized,
                _ => match g.adt(ty) {
                    Some(a) => {
                        packed = a.repr & crate::attr::PACKED != 0;
                        if matches!(g.itself(ty), Some(Tk::App(d, _)) if g.is_lang(d, La::BOX)) {
                            if !laid {
                                // The pointer comes first, whatever the allocator is.
                                Form::Box { offset: 0, wide: g.no_size(g.boxed(ty)) }
                            } else {
                                g.layout(ty);
                                let offset = g.field_off(ty, a.fields.bits()) as u32;
                                Form::Box { offset, wide: g.no_size(g.boxed(ty)) }
                            }
                        } else if a.is_enum() {
                            count = a.nvariants;
                            Form::Enum
                        } else {
                            Form::Fields
                        }
                    }
                    None => Form::Other,
                },
            }
        };
        let passing = match class {
            Class::Memory => match fx.moves(ty) {
                Ty::NONE => Passing::ByInstance,
                as_ if as_ == ty => Passing::ByAddress,
                as_ if g.is_fat(as_) => Passing::TwoRegisters,
                as_ if g.is_unit(as_) => Passing::Nothing,
                _ => Passing::OneRegister,
            },
            _ => Passing::ByAddress,
        };
        let scalar = if class == Class::One { fx.kind(ty) } else { 0 };
        let row = Row { ty: out(ty), form, class, scalar, passing, laid, packed, drops: fx.nd(ty), count };
        Ok(row)
    }
    fn inner(&mut self, ty: li::Ty) -> Res<li::Ty> {
        let (g, ty) = (self.fx.g, back(ty));
        if mods(ty) != 0 {
            return Ok(out(g.deref(ty).1));
        }
        Ok(out(match g.itself(ty) {
            Some(Tk::Array(of, _) | Tk::Slice(of)) => of,
            _ => g.boxed(ty),
        }))
    }
    fn is_mut(&mut self, pointer: li::Ty) -> bool {
        self.fx.g.deref(back(pointer)).0 == MUTREF
    }
    fn fields(&mut self, ty: li::Ty, variant: u32, to: &mut Vec<Field>) -> Res<()> {
        let (g, ty) = (self.fx.g, back(ty));
        if let Some(c) = self.closure_of(ty) {
            let list = c.caps.iter().enumerate();
            to.extend(list.map(|(n, ty)| Field { ty: out(*ty), number: n as u32, offset: 0 }));
            return Ok(());
        }
        let laid = self.fx.conc(ty);
        if laid {
            g.layout(ty);
        }
        let offset = |n: u32| if laid { g.field_off(ty, n) as u32 } else { 0 };
        if let Some(Tk::Tuple(..)) = g.itself(ty) {
            let list = g.tuple_of(ty).iter().enumerate();
            to.extend(list.map(|(n, ty)| Field { ty: out(*ty), number: n as u32, offset: offset(n as u32) }));
            return Ok(());
        }
        let a = g.adt(ty).ok_or(Refused::NoSuchPart)?;
        let (first, count) = if a.is_enum() {
            let v = &g.variants[a.variants.nth(variant)];
            (v.fields, v.nfields)
        } else {
            (a.fields, a.nfields)
        };
        let args: Vec<Ty> = match g.itself(ty) {
            Some(Tk::App(_, args)) => g.list(args).to_vec(),
            _ => vec![],
        };
        for n in 0..count {
            let id = first.nth(n);
            let of = g.fields[id].ty;
            let of = if args.is_empty() {
                of
            } else {
                self.fx.nz(g.subst(of, &args))
            };
            to.push(Field { ty: out(of), number: id.bits(), offset: offset(id.bits()) });
        }
        Ok(())
    }
    fn variants(&mut self, ty: li::Ty) -> Res<Vec<Variant>> {
        let (g, ty) = (self.fx.g, back(ty));
        let a = *g.adt(ty).ok_or(Refused::NoSuchPart)?;
        let (class, laid) = (self.fx.cls(ty), self.fx.conc(ty));
        let is_odd = laid && class == Cls::Agg && {
            let how = g.enc(ty);
            how.wide || how.kind & ODD != 0
        };
        let one = |n: u32| {
            let v = a.variants.nth(n);
            let open = Variant { number: v.bits(), tells: Tells::Never, at: 0, kind: 0, writes: None };
            if is_odd {
                return Ok(Variant { tells: Tells::Asked, ..open });
            }
            if class == Cls::Scalar || class == Cls::Unit {
                let value = g.disc(v);
                let tells = if class == Cls::Unit {
                    Tells::Always
                } else {
                    Tells::In { value, count: 1 }
                };
                return Ok(Variant { tells, kind: self.fx.kind(ty), writes: Some(value), ..open });
            }
            if !laid {
                return Ok(open);
            }
            let (tells, at, kind) = match g.is_variant(ty, v) {
                Is::Always => (Tells::Always, 0, 0),
                Is::Never => (Tells::Never, 0, 0),
                Is::In(at, kind, value, count) => (Tells::In { value, count }, at, kind),
                Is::Out(at, kind, value, count) => (Tells::NotIn { value, count }, at, kind),
            };
            let writes = match g.says(ty, v) {
                Some((to, how, value, _)) => Some((to, how, value)),
                None => None,
            };
            let (at, kind) = writes.map_or((at, kind), |(to, how, _)| (to, how));
            Ok(Variant { number: v.bits(), tells, at, kind, writes: writes.map(|w| w.2) })
        };
        let mut list = (0..a.nvariants).map(one).collect::<Res<Vec<_>>>()?;
        // Of one that is not said how it is told, too: all look at the same scalar.
        if let Some(known) = list.iter().find(|v| v.kind != 0).copied() {
            list.iter_mut()
                .filter(|v| v.kind == 0)
                .for_each(|v| (v.at, v.kind) = (known.at, known.kind));
        }
        Ok(list)
    }
    fn callee(&mut self, id: items_of::FnId) -> Res<Callee> {
        if let &items_of::Func { container: Container::Constructor(a, v), .. } = self.w.func(id) {
            let a = self.here().adt(a).map_err(other)?;
            let ad = &self.fx.g.adts[a];
            let def = if ad.is_enum() { mkdef(d::VARIANT, ad.variants.nth(v).bits()) } else { mkdef(d::CTOR, a.bits()) };
            return self.callee_of(self.fx.g.ctor_fn(def));
        }
        let f = self.here().fn_row(id).map_err(other)?;
        self.callee_of(f)
    }
    fn call_by(&mut self, method: items_of::FnId) -> By {
        match Door::text(self.w, self.w.func(method).name) {
            "call" => By::Shared,
            "call_mut" => By::Mut,
            _ => By::Once,
        }
    }
    fn fn_named(&mut self, ty: li::Ty) -> Res<(Callee, Vec<li::Ty>)> {
        let g = self.fx.g;
        let Some(Tk::FnDef(f, a)) = g.itself(back(ty)) else {
            return Err(Refused::NoSuchKind);
        };
        Ok((self.callee_of(f)?, g.tuple_of(a).iter().map(|ty| out(*ty)).collect()))
    }
    fn constant(&mut self, id: items_of::ConstId, args: &[li::Ty], ty: li::Ty) -> Res<Constants> {
        let g = self.fx.g;
        let is_static = self.w.const_(id).is_static;
        let c = self.here().const_row(id).map_err(other)?;
        if !args.is_empty() {
            let args = g.intern_tuple(&args.iter().map(|ty| back(*ty)).collect::<Vec<_>>());
            crate::ceval::need(g, c);
            if !self.fx.conc(args) {
                return Ok(Constants::Late(c.bits(), args.bits()));
            }
            let x = &g.kinsts[crate::ceval::inst(g, c, args)];
            return Ok(match x.number() {
                Some(n) => Constants::Number(n),
                None => self.object_or_wide(x.obj.get(), 0, ty),
            });
        }
        let k = &g.consts[c];
        if !k.kind.is_static() && !self.fx.incl {
            crate::ceval::need(g, c);
            return Ok(match k.number() {
                Some(n) => Constants::Number(n),
                None => self.object_or_wide(k.obj.peek(), 0, ty),
            });
        }
        if k.import.is_some() {
            crate::ceval::need(g, c);
            if g.meant_static(c).is_none() && !k.tls && k.val.peek() == 0 {
                return Ok(Constants::Slot(k.obj.peek()));
            }
        } else if k.tls && g.target.arch != crate::target::Arch::Wasm32 {
            crate::ceval::need(g, c);
            if g.layout(k.ty.peek()).size != 0 {
                return Ok(Constants::OfThread(k.obj.peek()));
            }
        }
        let before = self.fx.b.insts.len();
        // Whether it stands within `unsafe` is the checker's business.
        let was = std::mem::replace(&mut self.fx.uns, true);
        let e = self.fx.const_place(c);
        self.fx.uns = was;
        if self.fx.b.insts.len() != before {
            return Err(Refused::ConstantElsewhere);
        }
        Ok(match e.v() {
            V::S(r) if !is_static => match self.fx.b.cval(r) {
                Some(n) => Constants::Number(n),
                None if rk(r) == OBJ => Constants::Static(ri(r) as u32),
                None => return Err(Refused::ConstantElsewhere),
            },
            V::L(p, 0) | V::M(p, 0) if rk(p) == OBJ && is_static => Constants::Static(ri(p) as u32),
            V::L(p, off) | V::M(p, off) if rk(p) == OBJ && !is_static => self.object_or_wide(ri(p) as u32, off, ty),
            V::Unit if !is_static => Constants::Number(0),
            _ => return Err(Refused::ConstantElsewhere),
        })
    }
    fn evaluate(&mut self, ty: li::Ty, body: &mut li::Body<InToday>) -> Res<Constants> {
        let np = self
            .body
            .generics
            .kinds
            .iter()
            .filter(|kind| **kind != ParamKind::Lifetime)
            .count() as u32;
        let (c, args) = self.fx.const_of_lowered(np, back(ty), |b, tok| taken(b, body, tok));
        Ok(if np == 0 {
            Constants::Object(self.fx.g.consts[c].obj.peek(), 0)
        } else {
            Constants::Late(c.bits(), args.bits())
        })
    }
    fn float(&mut self, text: Symbol, ty: li::Ty) -> Res<i64> {
        super::slice::float_bits(back(ty), Door::text(self.w, text)).map(|n| n as i64).map_err(other)
    }
    fn text(&mut self, text: Symbol) -> Res<(u32, Option<u32>)> {
        let token = G::text_token(text).ok_or(Refused::Literal)?;
        // Equal texts share an object, as with today's reader.
        let (object, n) = self.fx.g.str_obj(token.payload());
        Ok((object, (token.kind() == k::STR).then_some(n)))
    }
    fn object(&mut self, ty: li::Ty, bytes: Vec<u8>, addresses: Vec<(u32, u32)>) -> u32 {
        let g = self.fx.g;
        let relocs = addresses.into_iter().map(|(at, object)| (at, object, 0)).collect();
        g.new_obj(Obj { cst: false, relocs, ..Obj::constant(bytes, 1 << g.layout(back(ty)).lg) })
    }
    fn size(&mut self, ty: li::Ty) -> u32 {
        self.fx.g.layout(back(ty)).size
    }
    fn array(&mut self, of: li::Ty, count: u32) -> li::Ty {
        out(self.fx.g.intern(Tk::Array(back(of), Len::of(count))))
    }
    fn tuple(&mut self, of: &[li::Ty]) -> li::Ty {
        let list: Vec<Ty> = of.iter().map(|ty| back(*ty)).collect();
        out(super::slice_types::tuple(self.fx.g, &list))
    }
    fn format(&mut self, text: Symbol, args: &[li::Ty]) -> Res<(u32, Result<Vec<FormatArg>, u32>)> {
        let text = Door::literal(self.w, text);
        let Some(Literal::Str(text)) = text.as_deref() else {
            return Err(Refused::Literal);
        };
        let object = |bytes: Vec<u8>| self.fx.g.new_obj(Obj { cst: false, ..Obj::constant(bytes, 1) });
        match self.fx.l_arguments(text, args.len()).ok_or(Refused::FormatName)? {
            Err(bytes) => {
                let n = bytes.len() as u32;
                Ok((object(bytes), Err(n)))
            }
            Ok((bytes, slots)) => {
                let object = object(bytes);
                let show = |(arg, kind): (usize, u8)| {
                    let by = self.fx.l_shows(kind, back(args[arg])).ok_or(Refused::FormatWidth)?;
                    Ok(FormatArg::Show { arg: arg as u32, by: out(by) })
                };
                Ok((object, Ok(slots.into_iter().map(show).collect::<Res<_>>()?)))
            }
        }
    }
    fn format_args(&mut self, count: u32) -> li::Ty {
        out(self.fx.l_format_args(count))
    }
    fn closures(&mut self, code: &lc::Code, params: &[ParamKind]) -> Res<()> {
        self.fx.pclos.clear();
        let _ = params;
        self.clos = self.fx.s_closures(self.w, code, self.body).map_err(other)?;
        self.by_item = Of::new(self.w, code, self.body, 0, self.clos.clone()).closures().clone();
        Ok(())
    }
    fn closure(&mut self, id: lc::ClosureId) -> li::Ty {
        out(self.clos[id.0 as usize].ty)
    }
}

impl<'g> Fx<'g> {
    /// Writes the instructions of `code` into `b`, and those of its closures into theirs.
    pub(super) fn s_lower(&mut self, w: &'g G, code: &lc::Code, body: &items_of::Body) -> super::slice::Res<()> {
        let mut at = if *super::slice::SUM { super::slice::ticks() } else { 0 };
        let (unwinds, params, ret) = (self.unw, &*body.generics.kinds, body.ret.erased);
        // The second reading, for arguments without a size: a pointer to a parameter, also one in a box, may be two
        // words there, which `Row` can't say.
        if self.wide {
            return no("LOWER SecondReading");
        }
        // It stays for all bodies: here each is read once, and a closure has a number that no other one gets.
        let mut lowerer = LOWERER.with(|l| l.take()).unwrap_or_default();
        let overflow = if self.leaves_overflow_open() {
            Overflow::ByInstance
        } else if self.nochk() {
            Overflow::Wraps
        } else {
            Overflow::Checked
        };
        let mut asked = Asked { fx: self, w, body, clos: vec![], by_item: HashMap::new() };
        let wanted = Wanted { code, params, ret, unwinds, overflow };
        let done = if *super::slice::ASKED {
            let mut tally = Default::default();
            let done = lowerer.lower(&mut timed::Timed { target: asked, tally: &mut tally }, wanted);
            let layouts = LAYOUTS.take();
            eprintln!("ASKED {} {} {}", tally.map(|(n, ns)| format!("{n} {ns}")).join(" "), layouts.0, layouts.1);
            done
        } else {
            lowerer.lower(&mut asked, wanted)
        };
        super::slice::lap(&mut at, 2);
        match done {
            Ok(done) => {
                for n in 1..code.fns.len() {
                    let mut b = Body::default();
                    b.clear();
                    b.lib = self.b.lib;
                    taken(&mut b, &mut done.bodies[n], self.p);
                    self.pclos[n - 1].body = b;
                }
                let tok = self.p;
                taken(&mut self.b, &mut done.bodies[0], tok);
                self.dead = true;
            }
            Err(Refused::Type) => return no(format!("LOWER type: {}", WHY.take())),
            Err(why @ (Refused::Intrinsic | Refused::ForeignFn)) => {
                return no(format!("LOWER {why:?} {}", WHY.take()));
            }
            Err(why) => return no(format!("LOWER {why:?}")),
        }
        LOWERER.with(|l| l.set(Some(lowerer)));
        Ok(())
    }
}

/// What `core/lower` has written goes into today's body. Lists change hands; those of `b` serve for the next one.
fn taken(b: &mut Body, x: &mut li::Body<InToday>, tok: u32) {
    use std::mem::swap;
    let ty = back;
    swap(&mut b.insts, &mut x.insts);
    swap(&mut b.extra, &mut x.extra);
    swap(&mut b.locals, &mut x.locals);
    b.locals.iter_mut().for_each(|l| l.gap = [0]);
    b.labels.clear();
    b.labels.extend(x.labels.iter().map(|refs| Lab { refs: *refs, alias: 0 }));
    b.loops.clear();
    b.loops
        .extend(x.loops.iter().map(|l| LoopRange { start: l.start, end: l.end, calls: l.calls }));
    swap(&mut b.bigs, &mut x.bigs);
    swap(&mut b.params, &mut x.params);
    swap(&mut b.bigcross, &mut x.far);
    b.gcalls = x.gcalls.iter().map(|c| (CallableBits::of_bits(c.0), c.1, c.2)).collect();
    b.gargs = x.gargs.iter().map(|t| ty(*t)).collect();
    // Of a call of a parameter today's tables want another place, see `tell_method`.
    let insts = &b.insts;
    let is_value = |i: u32| {
        let i = &insts[i as usize];
        i.a & GENF != 0 && x.gcalls[(i.a & !GENF) as usize].0 == FCALL.bits()
    };
    let told = x.told.iter().filter(|at| at.kind != pn::MAY || !is_value(at.inst));
    b.at = told.map(|at| At { i: at.inst, tok, kind: at.kind }).collect();
    swap(&mut b.due, &mut x.due);
    b.nodes = x
        .nodes
        .iter()
        .map(|n| Node { ty: ty(n.ty), p: n.at.0, off: n.offset, x: n.x, b: n.b, up: n.up })
        .collect();
    b.paths = x
        .paths
        .iter()
        .map(|p| Path { par: p.parent, fld: p.field, ty: ty(p.ty) })
        .collect();
    b.sret = x.result_at.map_or(NOREF, |r| r.0);
    b.ret = ty(x.ret);
    (b.ncalls, b.ndrops, b.max_args, b.unsorted) = (x.calls, x.drops, x.most_args, x.unsorted);
}

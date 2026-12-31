//! What `core/lower` asks of the compiler, answered from today's tables.
use super::form::InToday;
use super::*;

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
        (Routine::Floor, FLOOR),
        (Routine::Ceil, CEIL),
        (Routine::Trunc, TRUNC),
        (Routine::RoundTiesEven, RINT),
        (Routine::Round, ROUND),
    ]
};
const _: () = {
    let mut n = 0;
    while n < ROUTINES.len() {
        assert!(ROUTINES[n].0 as usize == n);
        n += 1;
    }
};
/// `Unary` counts as the instructions do.
const _: () = {
    use crate::ir::un;
    use Unary::*;
    let named = [
        (CountOnes, un::CTPOP),
        (LeadingZeros, un::CLZ),
        (TrailingZeros, un::CTZ),
        (SwapBytes, un::BSWAP),
        (ReverseBits, un::BITREV),
        (Sqrt, un::SQRT),
        (Abs, un::ABS),
        (Floor, un::FLOOR),
        (Ceil, un::CEIL),
        (Trunc, un::TRUNC),
        (RoundTiesEven, un::RINT),
        (Round, un::ROUND),
    ];
    let mut n = 0;
    while n < named.len() {
        assert!(named[n].0 as u32 == named[n].1 && Unary::ALL[n] as usize == n);
        n += 1;
    }
};
/// Kinds of scalars that take more than one load.
const ODD: u8 = crate::layouts::BOTHW | crate::layouts::MIXW;

impl Asked<'_, '_> {
    pub(super) fn callee_of(&mut self, f: FnId) -> Asks<Callee> {
        let g = self.fx.g;
        let fun = &g.fns[f];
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
                let is_instruction = intrinsic.is_none() && self.fx.has_simd(fun);
                if intrinsic.is_none() && !is_instruction {
                    self.detail = g.llvm_name(fun).unwrap_or(g.name(fun.name)).into();
                    return Err(Refused::Intrinsic);
                }
                let (number, generic) = (f.bits(), fun.np != 0);
                let is_clone = false;
                return Ok(Callee {
                    number,
                    generic,
                    is_clone,
                    told: None,
                    intrinsic,
                    has_body: is_instruction,
                    takes_result: false,
                    foreign: None,
                    is_instruction,
                });
            };
            return self.callee_of(body);
        }
        // A fn called by the method of `Fn` and its kind sees that method, but by `const_eval_select` its caller: see
        // `Fx::spread`.
        let is_choice = || self.fx.cur.is_some_and(|f| g.fns[f].intr == crate::builtin::intr::CHOOSE);
        let of_fn_trait = fun.home.as_trait().is_some_and(is_fn_trait);
        let told = if !g.loud || !fun.track && fun.home.as_trait().is_none() || of_fn_trait && !is_choice() {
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
            foreign: fun.cabi.then(|| ForeignAbi {
                fixed: fun.vari.then_some(fun.params.len()),
                by_signature: self.fx.c_open(fun),
                is_method: fun.has_self && fun.of_trait().is_some(),
            }),
            // The bodies of `lib/simd.rs` are for vectors of which there is no instruction.
            is_instruction: g.in_vectors(fun),
        })
    }
    /// Those of which `core/lower` knows the instructions.
    fn intrinsic_of(&self, number: u8) -> Option<Intrinsic> {
        use crate::builtin::intr;
        use crate::target::Arch;
        let arch = self.fx.g.target.arch;
        Some(match number {
            intr::SIZE | intr::ALIGN | intr::NEEDS_DROP | intr::VARIANTS | intr::LANES | intr::UNFIT | intr::AVX => {
                Intrinsic::Asks(number as u32)
            }
            intr::CONSTS => Intrinsic::AsksProgram(number as u32),
            intr::OFLOW => Intrinsic::HasChecks(Check::Overflow),
            intr::UB => Intrinsic::HasChecks(Check::Undefined),
            intr::DROP => Intrinsic::Drops,
            intr::SIZE_VAL => Intrinsic::SizeOfValue,
            intr::ALIGN_VAL => Intrinsic::AlignOfValue,
            intr::ADD => Intrinsic::Overflowing(Sum::Add),
            intr::SUB => Intrinsic::Overflowing(Sum::Sub),
            intr::MUL => Intrinsic::Overflowing(Sum::Mul),
            intr::ROL | intr::ROR => Intrinsic::Rotates { left: number == intr::ROL },
            intr::CTPOP..intr::ALOAD => {
                let what = Unary::ALL[(number - intr::CTPOP) as usize];
                let routine = match what {
                    Unary::Floor => Routine::Floor,
                    Unary::Ceil => Routine::Ceil,
                    Unary::Trunc => Routine::Trunc,
                    Unary::RoundTiesEven => Routine::RoundTiesEven,
                    Unary::Round => Routine::Round,
                    Unary::CountOnes
                    | Unary::LeadingZeros
                    | Unary::TrailingZeros
                    | Unary::SwapBytes
                    | Unary::ReverseBits
                    | Unary::Sqrt
                    | Unary::Abs => return Some(Intrinsic::Unary(what)),
                };
                // SSE2 does not round, wasm not away from zero.
                match arch {
                    Arch::Arm64 => Intrinsic::Unary(what),
                    Arch::Wasm32 if what != Unary::Round => Intrinsic::Unary(what),
                    _ => Intrinsic::Rounds(routine),
                }
            }
            // wasm has no threads: there core says what they do, as also where a loop is needed.
            intr::ALOAD..=intr::ACASW if arch == Arch::Wasm32 => return None,
            intr::AAND..=intr::AUMIN if arch == Arch::X64 => return None,
            intr::ALOAD => Intrinsic::AtomicLoad,
            intr::ASTORE => Intrinsic::AtomicStore,
            intr::ACAS | intr::ACASW => Intrinsic::ComparesAndSwaps,
            intr::AXCHG..=intr::AUMIN => {
                use li::Op::*;
                // Whether a number has a sign says its type.
                const BY: [li::Op; 9] = [AXCHG, AADD, AAND, AOR, AXOR, AMAX, AMIN, AMAX, AMIN];
                Intrinsic::Exchanges(BY[(number - intr::AXCHG) as usize])
            }
            intr::FENCE | intr::CFENCE => Intrinsic::Fence { only_compiler: number == intr::CFENCE },
            intr::TYPE_NAME => Intrinsic::TypeName,
            intr::NUMBER => Intrinsic::Number,
            intr::HIDE => Intrinsic::Hides,
            intr::FORGET => Intrinsic::Forgets,
            intr::ASM => Intrinsic::Assembly,
            intr::CALLER => Intrinsic::Caller,
            intr::TRANSMUTE => Intrinsic::Transmute,
            intr::DISCR => Intrinsic::Discriminant,
            intr::READ => Intrinsic::Read,
            // Behind it comes `arith_offset`.
            intr::OFFSET..intr::READ => Intrinsic::Offset { stays: number == intr::OFFSET },
            intr::WADD..=intr::UMUL => {
                Intrinsic::Wraps([li::Op::WADD, li::Op::WSUB, li::Op::WMUL][(number - intr::WADD) as usize % 3])
            }
            intr::HALT => Intrinsic::Stop,
            intr::NOWHERE => Intrinsic::Nowhere,
            _ => return None,
        })
    }
    /// Where a static is.
    fn static_(&mut self, c: ConstId) -> Asks<Constants> {
        let g = self.fx.g;
        let k = &g.consts[c];
        if k.import.is_none() && !k.tls && self.fx.cmode {
            // A constant needs no more than the address: the evaluator asks for the value when it reads it. Nothing is
            // read of one without content, but it may be a cycle.
            crate::ceval::declare(g, c);
            if self.fx.cls(k.ty.peek()) == Cls::Unit {
                crate::ceval::need(g, c);
            }
            return Ok(Constants::Static(k.obj.peek()));
        }
        crate::ceval::need(g, c);
        let here = Constants::Static(k.obj.peek());
        if k.import.is_some() {
            // No constant can read it. Who writes the program makes an address in a constant that of the static, not of
            // the slot that has it.
            if self.fx.cmode {
                return Ok(here);
            }
            // One of this program, or behind an address that the loader finds out. The slot itself may have the address
            // as its value.
            return match g.meant_static(c) {
                Some(own) => self.static_(own),
                None if k.tls => Err(Refused::ConstantElsewhere),
                None if k.val.peek() != 0 => Ok(here),
                None => Ok(Constants::Slot(k.obj.peek())),
            };
        }
        // Each thread has its own; on wasm there is one thread, and one without size is the same for all.
        if k.tls && g.target.arch != crate::target::Arch::Wasm32 && g.layout(k.ty.peek()).size != 0 {
            return Ok(Constants::OfThread(k.obj.peek()));
        }
        Ok(here)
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
            call_unsized: FCALLM.bits(),
            call_pointer: FPTR.bits(),
            clone: FCLONE.bits(),
            const_param: crate::ceval::CPAR.bits(),
            const_param_words: [crate::ceval::CPAR_LO.bits(), crate::ceval::CPAR_HI.bits()],
            wide: out(t::U128),
            signed_wide: out(t::I128),
            two_words: out(self.fx.g.intern_tuple(&[t::USIZE, t::USIZE])),
            routines: std::array::from_fn(|n| FRT.nth(ROUTINES[n].1).bits()),
            asks_overflow: crate::builtin::intr::OFLOW as u32,
            asks_size: crate::builtin::intr::SIZE as u32,
            asks_align: crate::builtin::intr::ALIGN as u32,
            asks_step: crate::builtin::intr::UPCAST as u32,
            asks_length: crate::builtin::intr::ULEN as u32,
            word: out(if self.fx.g.pw == 8 { t::U64 } else { t::U32 }),
            pointer_bits: self.fx.g.pw * 8,
            is_wasm: self.fx.g.target.arch == crate::target::Arch::Wasm32,
            size_of_tail: FSIZE.bits(),
            align_of_tail: FALIGN.bits(),
            drop_with_tail: FDROPM.bits(),
            asks_name: crate::builtin::intr::NAME as u32,
            call_by: [CallBy::FnOnce, CallBy::FnMut, CallBy::Fn].map(|by| out(by.tag())),
        }
    }
    fn ty(&mut self, term: Term, _: &[ParamKind]) -> Asks<Option<li::Ty>> {
        if !term.is_local() && derust_traits::items::Items::terms(self.fx.g).kind(term).is_lifetime() {
            return Ok(None);
        }
        self.type_of(term).map(|ty| Some(out(ty)))
    }
    fn row(&mut self, ty: li::Ty) -> Asks<Row> {
        let (g, ty) = (self.fx.g, back(ty));
        let fx = &*self.fx;
        // A constant argument stands among types, but nothing is of it.
        if mods(ty) == 0 && matches!(g.itself(ty), Some(Tk::Val(..))) {
            return Ok(Row {
                ty: out(ty),
                form: Form::Other,
                class: Class::Unit,
                tail: Tail::Sized,
                scalar: 0,
                passing: Passing::Nothing,
                laid: false,
                packed: None,
                drops: false,
                count: 0,
            });
        }
        let class = match fx.cls(ty) {
            Cls::Unit => Class::Unit,
            Cls::Scalar => Class::One,
            Cls::Fat => Class::Two,
            Cls::Agg => Class::Memory,
        };
        let (mut laid, mut count) = (fx.g.plain(ty), 0);
        let packed = Some(g.packed(ty)).filter(|_| g.packed_to(ty) != u8::MAX);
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
                Some(Tk::Tuple(..)) => {
                    count = g.tuple_of(ty).len() as u32;
                    Form::Fields
                }
                Some(Tk::FnDef(..)) => Form::FnName,
                Some(Tk::FnPtr(..)) => Form::FnPointer,
                // One of another body, among the arguments that this one is written for.
                Some(Tk::Closure(..)) if fx.own_closure(ty).is_none() && laid => Form::Param,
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
                            count = a.nfields;
                            Form::Fields
                        }
                    }
                    None => Form::Other,
                },
            }
        };
        let passing = match class {
            // Also what an opaque type is, in a body that has no parameters of its own.
            Class::Memory if fx.is_param(ty) => Passing::ByInstance,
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
        let tail = if !g.no_size(ty) {
            Tail::Sized
        } else if g.tail(ty) == crate::layouts::DYN_TAIL {
            Tail::Object
        } else {
            Tail::Slice
        };
        let row = Row {
            ty: out(ty),
            form,
            class,
            tail,
            scalar,
            passing,
            laid,
            packed,
            drops: fx.nd(ty),
            count,
        };
        Ok(row)
    }
    fn inner(&mut self, ty: li::Ty) -> Asks<li::Ty> {
        let (g, ty) = (self.fx.g, back(ty));
        if mods(ty) != 0 {
            return Ok(out(g.deref(ty).1));
        }
        Ok(out(match g.itself(ty) {
            Some(Tk::Array(of, _) | Tk::Slice(of)) => of,
            _ => g.boxed(ty),
        }))
    }
    fn held(&mut self, ty: li::Ty) -> li::Ty {
        let g = self.fx.g;
        out(g.intern_app(g.lang_adt(La::HELD), &[back(ty)]))
    }
    fn ends(&mut self, sized: li::Ty, unsized_: li::Ty) -> (li::Ty, li::Ty) {
        let (sized, unsized_) = self.fx.g.unsized_end(back(sized), back(unsized_));
        (out(self.fx.with_items(sized)), out(self.fx.with_items(unsized_)))
    }
    fn has_cell(&mut self, ty: li::Ty) -> bool {
        let (g, ty) = (self.fx.g, back(ty));
        g.hasp(ty) || g.hasj(ty) || g.cells(ty)
    }
    fn is_enum(&mut self, ty: li::Ty) -> bool {
        self.fx.g.adt(back(ty)).is_some_and(|a| a.is_enum())
    }
    fn is_object(&mut self, ty: li::Ty) -> bool {
        self.fx.g.is_dyn(back(ty))
    }
    fn is_raw(&mut self, ty: li::Ty) -> bool {
        self.fx.g.deref(back(ty)).0 > MUTREF
    }
    fn is_mut(&mut self, pointer: li::Ty) -> bool {
        self.fx.g.deref(back(pointer)).0 == MUTREF
    }
    fn fields(&mut self, ty: li::Ty, variant: u32, to: &mut Vec<Field>) -> Asks<()> {
        let (g, ty) = (self.fx.g, back(ty));
        if let Some(captures) = self.captures.get(&ty) {
            let list = captures.iter().enumerate();
            to.extend(list.map(|(n, ty)| Field { ty: out(*ty), number: n as u32, offset: 0 }));
            return Ok(());
        }
        let laid = self.fx.g.plain(ty);
        if laid {
            g.layout(ty);
            // Nobody can tell where a field of an `extern` type is. Today's reader has the panic for that.
            if g.no_size(ty) && g.thin_end(ty).is_some() {
                return Err(Refused::Unsized);
            }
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
                self.fx.with_items(g.subst(of, &args))
            };
            // In the instructions the opaque types that this body defines are what is behind them already.
            let of = (self.fx.hidt.iter())
                .fold(of, |of, (it, hidden)| g.swap(of, g.intern(Tk::Proj(*it, g.intern_tuple(&[]))), *hidden));
            to.push(Field { ty: out(g.told_in_time(of)), number: id.bits(), offset: offset(id.bits()) });
        }
        Ok(())
    }
    fn discriminant(&mut self, ty: li::Ty, variant: u32) -> Asks<u128> {
        let g = self.fx.g;
        let of = g.adt(back(ty)).ok_or(Refused::NoSuchPart)?.variants.nth(variant);
        // The number itself comes last: it may have to be evaluated.
        g.disc(of);
        let n = g.disc128(of).cast_unsigned();
        // One of an unsigned type may stand there as if it had a sign.
        let of_type = g.adt(back(ty)).and_then(|a| a.int_type()).unwrap_or(t::ISIZE);
        let unused = 128 - 8 * g.layout(of_type).size;
        Ok(if is_signed(of_type) { n } else { n << unused >> unused })
    }
    fn variants(&mut self, ty: li::Ty) -> Asks<Vec<Variant>> {
        let (g, ty) = (self.fx.g, back(ty));
        let a = *g.adt(ty).ok_or(Refused::NoSuchPart)?;
        let (class, laid) = (self.fx.cls(ty), self.fx.g.plain(ty));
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
        let mut list = (0..a.nvariants).map(one).collect::<Asks<Vec<_>>>()?;
        // Of one that is not said how it is told, too: all look at the same scalar.
        if let Some(known) = list.iter().find(|v| v.kind != 0).copied() {
            list.iter_mut()
                .filter(|v| v.kind == 0)
                .for_each(|v| (v.at, v.kind) = (known.at, known.kind));
        }
        Ok(list)
    }
    fn callee(&mut self, id: ids::FnId) -> Asks<Callee> {
        self.callee_of(self.fx.g.fn_of_number(id))
    }
    fn overflow(&mut self, of: lc::ClosureId) -> Overflow {
        let fx = &mut *self.fx;
        // Without closures nobody has asked for them.
        let flags = self.flags.get(of.index()).copied().unwrap_or(fx.b.lib);
        let of_body = std::mem::replace(&mut fx.b.lib, flags);
        let does = if fx.leaves_overflow_open() {
            Overflow::ByInstance
        } else if fx.nochk() {
            Overflow::Wraps
        } else {
            Overflow::Checked
        };
        fx.b.lib = of_body;
        does
    }
    fn assembly(
        &mut self,
        number: li::Ty,
        inputs: &[li::Ty],
        is_symbol: &[bool],
        outputs: &[li::Ty],
    ) -> Asks<derust_lower::Assembly> {
        let g = self.fx.g;
        let Some(Tk::Val(_, n, _)) = g.itself(back(number)) else {
            return Err(Refused::NoSuchValue);
        };
        let assembly = self.assemblies.get(n as usize).ok_or(Refused::NoSuchValue)?;
        if assembly.is_naked() {
            self.fx.b.lib |= crate::pre::NAKED;
        }
        let types = |list: &[li::Ty]| list.iter().map(|ty| back(*ty)).collect::<Vec<_>>();
        Ok(assembly.lowered(g, &types(inputs), is_symbol, &types(outputs)))
    }
    fn as_instruction(&mut self) -> u32 {
        crate::ir::SIMDC | self.fx.level()
    }
    fn runs_assembly(&mut self) -> Asks<(u32, u32)> {
        let found = self.fx.g.core_fn_at("intrinsics_", "asm_");
        found.map(|f| (f.bits(), crate::ir::SIMDC)).ok_or(Refused::Intrinsic)
    }
    fn has_checks(&mut self, which: Check) -> Setting {
        use crate::builtin::intr;
        use crate::pre::{ASKS, DEPENDS};
        let fx = &mut *self.fx;
        let g = fx.g;
        let wraps = g.opt.has(crate::opt::WRAP);
        let (flag, setting) = match which {
            // What the program is made with, also in the library. The own code of a real crate is without these
            // checks, as that of rustc's std is, but what a program calls of its generic fns has them if it wants to:
            // see `pre::LAX`.
            Check::Undefined if crate::inside() || g.in_lib(fx.module) && g.asking() => {
                (ASKS, Setting::ByInstance(intr::UB as u32))
            }
            Check::Undefined => (DEPENDS, Setting::Is(g.ub)),
            // Programs of a project share the body and may differ in it.
            Check::Overflow if wraps || crate::project::on() || g.mixes_overflow() => {
                (DEPENDS, Setting::ByInstance(intr::OFLOW as u32))
            }
            Check::Overflow => (DEPENDS, Setting::Is(true)),
        };
        fx.b.lib |= flag;
        setting
    }
    /// It is a value of `core::intrinsics::AtomicOrdering`, which stands in this order.
    fn ordering(&mut self, ty: li::Ty) -> Option<Ordering> {
        use Ordering::*;
        match self.fx.g.itself(back(ty)) {
            Some(Tk::Val(_, n, _)) => [Relaxed, Release, Acquire, AcqRel, SeqCst].get(n as usize).copied(),
            _ => None,
        }
    }
    /// We do not reorder anything. x86-64 only moves loads before earlier stores.
    fn needs_fence(&mut self, how: Ordering) -> bool {
        match self.fx.g.target.arch {
            crate::target::Arch::Arm64 => true,
            crate::target::Arch::X64 => how == Ordering::SeqCst,
            crate::target::Arch::Wasm32 => false,
        }
    }
    fn needs_atomic_load(&mut self, how: Ordering) -> bool {
        self.fx.g.target.arch != crate::target::Arch::X64 && how != Ordering::Relaxed
    }
    fn needs_atomic_store(&mut self, how: Ordering) -> bool {
        how == Ordering::SeqCst || self.fx.g.target.arch != crate::target::Arch::X64 && how != Ordering::Relaxed
    }
    fn location(&mut self, token: u32, in_closure: bool) -> Option<u32> {
        let g = self.fx.g;
        (!g.loud || in_closure || !self.fx.b.track).then(|| crate::places::caller(g, g.callpos(token)))
    }
    fn call_by(&mut self, method: ids::FnId) -> By {
        match Door::text(self.fx.g, Door::func(self.fx.g, method).name) {
            "call" | "async_call" => By::Shared,
            "call_mut" | "async_call_mut" => By::Mut,
            _ => By::Once,
        }
    }
    fn is_async_call(&mut self, method: ids::FnId) -> bool {
        let of = self.fx.g.fns[self.fx.g.fn_of_number(method)].of_trait();
        of.is_some_and(|tr| self.fx.g.async_rank(tr).is_some())
    }
    fn fn_named(&mut self, ty: li::Ty) -> Asks<(Callee, Vec<li::Ty>)> {
        let g = self.fx.g;
        let Some(Tk::FnDef(f, a)) = g.itself(back(ty)) else {
            return Err(Refused::NoSuchKind);
        };
        Ok((self.callee_of(f)?, g.tuple_of(a).iter().map(|ty| out(*ty)).collect()))
    }
    fn foreign_pointer(&mut self, ty: li::Ty) -> Option<ForeignAbi> {
        let g = self.fx.g;
        let Some(Tk::FnPtr(signature, _)) = g.itself(back(ty)) else {
            return None;
        };
        let (params, _, marks) = g.ptr_sig(signature);
        let fixed = (marks & crate::door::VARIADIC != 0).then_some(params.len() as u32);
        (marks & crate::door::FOREIGN != 0).then_some(ForeignAbi { fixed, by_signature: true, is_method: false })
    }
    fn constant(&mut self, id: ids::ConstId, args: &[li::Ty], ty: li::Ty, in_closure: bool) -> Asks<Constants> {
        let g = self.fx.g;
        // A closure in the value of a constant asks for others when it runs: they may be made of this one.
        let is_later = self.fx.cmode && in_closure;
        let c = ConstId::at(id.0);
        let is_static = g.consts[c].kind.is_static();
        if !args.is_empty() {
            let args = g.intern_tuple(&args.iter().map(|ty| back(*ty)).collect::<Vec<_>>());
            crate::ceval::need(g, c);
            if is_later || !self.fx.g.plain(args) {
                return Ok(Constants::Late(c.bits(), args.bits()));
            }
            let x = &g.kinsts[crate::ceval::inst(g, c, args)];
            return Ok(match x.number() {
                Some(n) => Constants::Number(n),
                None => self.object_or_wide(x.obj.get(), 0, ty),
            });
        }
        if is_static {
            return self.static_(c);
        }
        if is_later || crate::ceval::within(g, c) {
            return Ok(Constants::Late(c.bits(), g.intern_tuple(&[]).bits()));
        }
        crate::ceval::need(g, c);
        Ok(match g.consts[c].number() {
            Some(n) => Constants::Number(n),
            None => self.object_or_wide(g.consts[c].obj.peek(), 0, ty),
        })
    }
    fn evaluate(&mut self, ty: li::Ty, body: &mut li::Body<InToday>) -> Asks<(u32, u32)> {
        let np = self.np;
        let g = self.fx.g;
        let (c, args) = self.fx.const_of_lowered(np, back(ty), |b| form::taken(g, b, body));
        Ok((c.bits(), args.bits()))
    }
    /// Named as `h2q`, `q2u8` and `qadd` in lib/intrins.rs.
    fn soft(&mut self, what: Soft) -> Asks<u32> {
        let g = self.fx.g;
        let letter = |ty: Ty| match ty {
            t::F16 => "h",
            t::F32 => "s",
            t::F64 => "d",
            t::F128 => "q",
            t::I128 => "i",
            t::U128 => "u",
            other => unreachable!("{other:?} is no float"),
        };
        let name = match what {
            Soft::Cast { from, to } if is_int(back(to)) => format!("{}2{}", letter(back(from)), g.tyname(back(to))),
            Soft::Cast { from, to } => format!("{}2{}", letter(back(from)), letter(back(to))),
            Soft::Operate(op) => format!("q{}", format!("{op:?}").to_lowercase()),
        };
        let found = g.core_fn_at("intrinsics_", &name);
        found.map(|f| f.bits()).ok_or_else(|| {
            self.detail = name;
            Refused::Intrinsic
        })
    }
    fn resumed(&mut self, kind: CoroutineKind, has_panicked: bool) -> Asks<u32> {
        let what = match kind {
            CoroutineKind::Async => "async_fn_resumed",
            CoroutineKind::AsyncGen => "async_gen_fn_resumed",
            CoroutineKind::Coroutine => "coroutine_resumed",
            CoroutineKind::Gen => "gen_fn_none",
        };
        let name = format!("panic_const_{what}{}", if has_panicked { "_panic" } else { "" });
        let found = self.fx.g.core_item(&["panicking", "panic_const"], &name);
        found.map(|f| f.bits()).ok_or_else(|| {
            self.detail = name;
            Refused::Intrinsic
        })
    }
    fn float(&mut self, text: Symbol, ty: li::Ty) -> Asks<u128> {
        float_bits(back(ty), Door::text(self.fx.g, text)).ok_or(Refused::Literal)
    }
    fn text(&mut self, text: Symbol) -> Asks<(u32, Option<u32>)> {
        let token = G::text_token(text).ok_or(Refused::Literal)?;
        // Equal texts share an object, as with today's reader.
        let (object, n) = self.fx.g.str_obj(token.payload());
        let is_slice = token.kind() == k::STR || crate::lex::is_cstr(self.fx.g.lit(token.payload()));
        Ok((object, is_slice.then_some(n)))
    }
    fn object(&mut self, ty: li::Ty, bytes: Vec<u8>, addresses: Vec<(u32, u32)>) -> u32 {
        let g = self.fx.g;
        let relocs = addresses.into_iter().map(|(at, object)| (at, object, 0)).collect();
        g.new_obj(Obj { cst: false, relocs, ..Obj::constant(bytes, 1 << g.layout(back(ty)).lg) })
    }
    fn size(&mut self, ty: li::Ty) -> u32 {
        self.fx.g.layout(back(ty)).size
    }
    fn align(&mut self, ty: li::Ty) -> u32 {
        1 << self.fx.g.layout(back(ty)).lg
    }
    fn has_own_call(&mut self, ty: li::Ty) -> bool {
        matches!(self.fx.g.itself(back(ty)), Some(Tk::Closure(..) | Tk::Dyn(..)))
    }
    fn may_transmute(&mut self, from: li::Ty, to: li::Ty) -> Asks<()> {
        // Those of std are rustc's to judge.
        let (g, from, to) = (self.fx.g, back(from), back(to));
        // Of what hangs on parameters nobody asks here.
        let is_known = g.plain(from) && g.plain(to) && !g.no_size(from) && !g.no_size(to);
        if self.fx.of_lib() || !is_known || g.layout(from).size == g.layout(to).size {
            Ok(())
        } else {
            Err(Refused::DifferentSizes)
        }
    }
    fn valid_tags(&mut self, from: li::Ty, to: li::Ty) -> Tags {
        self.fx.valid_tags(back(from), back(to))
    }
    fn without_size(&mut self, ty: li::Ty) -> Asks<Unsized> {
        let (g, t) = (self.fx.g, back(ty));
        let align = g.layout(t).align();
        let drops = g.needs_drop(t);
        let is_object = g.is_dyn(t);
        if is_object || g.tail(t) != DYN_TAIL && !drops || matches!(g.itself(t), Some(Tk::Slice(_))) || t == t::STR {
            let ends = if is_object {
                let drop = g.intern(Tk::FnPtr(g.intern_tuple(&[t::USIZE, t::UNIT]), t::UNMARKED));
                Ends::Object { drop: out(drop) }
            } else {
                let [each, before] = [intr::PER, intr::FIXED].map(|what| g.about(what.into(), t));
                let of = match g.itself(t) {
                    Some(Tk::Slice(element)) => Some(out(element)),
                    _ => None,
                };
                Ends::Elements { each, before, of }
            };
            return Ok(Unsized { ends, align, drops, own: None, parts: vec![] });
        }
        let (last, last_ty) = g.last_field(t);
        let fields = g.drop_fields(t);
        let own = g.adt(t).and_then(|a| Some((a, a.drop.get()?))).map(|(a, im)| {
            let drop = FnId::of(g.iitems[g.timpls[im].items as usize].def());
            let args = if g.fns[drop].np == 0 {
                vec![]
            } else {
                let Some(found) = g.select(DROP, t, 0) else {
                    fail(a.tok, "`Drop` is not implemented for all types of this kind")
                };
                g.tuple_of(found.iargs).iter().map(|ty| out(*ty)).collect()
            };
            (drop.bits(), args)
        });
        let packed = g.packed_to(t);
        let last_field = LastField {
            offset: g.field_off(t, last) as u32,
            ty: out(last_ty),
            drops: fields.iter().any(|field| field.1 == last),
            packed: (packed != u8::MAX).then(|| 1 << packed),
        };
        let parts = fields.iter().filter(|field| field.1 != last);
        let parts = parts.map(|field| (g.field_off(t, field.1) as u32, out(field.2))).collect();
        Ok(Unsized { ends: Ends::Field(last_field), align, drops, own, parts })
    }
    fn array(&mut self, of: li::Ty, count: u32) -> li::Ty {
        out(self.fx.g.intern(Tk::Array(back(of), Len::of(count))))
    }
    fn tuple(&mut self, of: &[li::Ty]) -> li::Ty {
        let list: Vec<Ty> = of.iter().map(|ty| back(*ty)).collect();
        out(if list.is_empty() {
            t::UNIT
        } else {
            self.fx.g.intern_tuple(&list)
        })
    }
    fn format(&mut self, text: Symbol, args: &[li::Ty]) -> Asks<(u32, Result<Vec<FormatArg>, u32>)> {
        let text = Door::literal(self.fx.g, text);
        let Some(Literal::Str(text)) = text.as_deref() else {
            return Err(Refused::Literal);
        };
        let object = |bytes: Vec<u8>| self.fx.g.new_obj(Obj { cst: false, ..Obj::constant(bytes, 1) });
        match self.fx.template_of(text, args.len()).ok_or(Refused::FormatName)? {
            Err(bytes) => {
                let n = bytes.len() as u32;
                Ok((object(bytes), Err(n)))
            }
            Ok((bytes, slots)) => {
                let object = object(bytes);
                let show = |(arg, kind): (usize, u8)| match self.fx.shown_by(kind, back(args[arg])) {
                    Some(by) => FormatArg::Show { arg: arg as u32, by: out(by) },
                    None => FormatArg::Count { arg: arg as u32, by: self.fx.maker_of_count().bits() },
                };
                Ok((object, Ok(slots.into_iter().map(show).collect())))
            }
        }
    }
    fn format_args(&mut self, count: u32) -> li::Ty {
        out(self.fx.array_of_arguments(count))
    }
    fn begin(&mut self, code: &lc::Code, _: &[ParamKind]) -> Asks<()> {
        self.fx.pclos.clear();
        self.add_closures(code)?;
        self.tell_hidden(code)
    }
    fn closure(&mut self, id: lc::ClosureId) -> li::Ty {
        out(self.by_number[id.0 as usize])
    }
}
/// The bits of a literal.
fn float_bits(ty: Ty, text: &str) -> Option<u128> {
    let text = text.replace('_', "");
    let text = ["f16", "f32", "f64", "f128"]
        .iter()
        .find_map(|s| text.strip_suffix(s))
        .unwrap_or(&text);
    match ty {
        t::F32 => text.parse::<f32>().ok().map(|x| x.to_bits().into()),
        t::F64 => text.parse::<f64>().ok().map(|x| x.to_bits().into()),
        t::F16 => Some(crate::fx::soft::parse(text, crate::fx::soft::HALF)),
        t::F128 => Some(crate::fx::soft::parse(text, crate::fx::soft::QUAD)),
        _ => None,
    }
}

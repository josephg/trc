//! A stand-in for the compiler's tables: layouts worked out from the fields that rustc's driver has written. They need
//! not be those of rustc. What matters is that the pass is asked to do the same work: most types have a layout, enums
//! have a tag or a niche, small structs go in registers.

use derust_lower::ir::Ty;
use derust_lower::{
    CallBy, Callee, Class, Constants, Field, Form, FormatArg, Known, Passing, Refused, Row, Target, Tells, Variant,
};
use derust_run_world::body::code::{ClosureId, Code, Op};
use derust_run_world::body::door::Door;
use derust_run_world::body::items::{AdtId, ConstId, Container, FnId};
use derust_run_world::body::token::{Literal, Symbol};
use derust_run_world::solver::term::{D, K, T, Terms, flag, prim};
use derust_run_world::world::World;
use rustc_hash::FxHashMap;

pub struct Layouts<'w> {
    w: &'w World,
    terms: Terms<'w>,
    known: Known,
    sizes: FxHashMap<T, Laid>,
    dropped: FxHashMap<T, bool>,
    closures: Vec<T>,
    /// Texts and other objects, as the compiler would keep them.
    bytes: Vec<u8>,
    objects: u32,
    argument: T,
}
/// `None` where parameters decide.
type Laid = Option<Layout>;
#[derive(Clone, Copy)]
struct Layout {
    size: u32,
    align: u32,
}
type Res<X> = Result<X, Refused>;

fn ty(term: T) -> Ty {
    Ty(term.0)
}
fn term(ty: Ty) -> T {
    T(ty.0)
}
/// Terms that are no types of a program, for what calls name by a type.
const NUMBERS: u32 = 1 << 30;

impl<'w> Layouts<'w> {
    pub fn new(w: &'w World) -> Self {
        let prims = &w.w.prims;
        let int = |p: u8| ty(prims[p as usize]);
        let [i8_, u8_] = [prim::I8, prim::U8];
        let known = Known {
            unit: ty(w.w.unit),
            never: int(prim::NEVER),
            bool_: int(0),
            usize_: int(prim::USIZE),
            floats: [int(17), int(18)],
            ints: [
                int(u8_),
                int(u8_ + 1),
                int(u8_ + 2),
                int(u8_ + 3),
                int(i8_),
                int(i8_ + 1),
                int(i8_ + 2),
                int(i8_ + 3),
            ],
            call_value: NUMBERS,
            call_pointer: NUMBERS + 1,
            clone: NUMBERS + 2,
            const_param: NUMBERS + 3,
            call_by: [int(u8_), int(u8_ + 1), int(u8_ + 2)],
        };
        Layouts {
            w,
            terms: Terms::new(w.global()),
            known,
            sizes: FxHashMap::default(),
            dropped: FxHashMap::default(),
            closures: Vec::new(),
            bytes: Vec::new(),
            objects: 0,
            argument: w.w.unit,
        }
    }
    fn k(&self, t: T) -> K {
        self.terms.k(t)
    }
    fn kids(&self, t: T) -> Vec<T> {
        self.terms.kids(t).to_vec()
    }
    /// Those that are no lifetimes and no predicates: the fields of a tuple, or of a closure.
    fn is_unsized(&mut self, t: T) -> bool {
        match self.k(t) {
            K::Slice | K::Dyn | K::Prim(prim::STR) => true,
            K::Adt(d) => {
                let adt = self.w.adt(AdtId(d.0));
                let last = adt.variants.last().and_then(|v| v.fields.last()).map(|f| f.ty);
                // Hardly any struct ends so, and only by its own parameter or by a slice.
                !adt.is_enum
                    && last.is_some_and(|last| {
                        matches!(self.k(last), K::Param(_) | K::Slice | K::Prim(prim::STR)) && {
                            let last = self.with(last, t);
                            last != t && matches!(self.k(last), K::Slice | K::Dyn | K::Prim(prim::STR))
                        }
                    })
            }
            _ => false,
        }
    }
    /// The type of a field for the arguments of the struct `of`.
    fn with(&mut self, field: T, of: T) -> T {
        if !self.terms.has(field, flag::PARAM | flag::NAMED) {
            return field;
        }
        let args = self.kids(of);
        self.terms.map(field, 0, &mut |ts, t, _| {
            if !ts.has(t, flag::PARAM | flag::NAMED) {
                return Some(t);
            }
            match ts.k(t) {
                K::Param(n) | K::Named(n) => args.get(n as usize).copied(),
                _ => None,
            }
        })
    }
    fn parts(&mut self, t: T, variant: u32) -> Vec<T> {
        match self.k(t) {
            K::Tuple => self.kids(t),
            K::Closure(_) => {
                // Its last argument is the tuple of what it holds.
                let holds = *self.terms.kids(t).last().expect("kind, signature, captures");
                self.kids(holds)
            }
            K::Adt(d) => {
                let adt = self.w.adt(AdtId(d.0));
                let fields = adt.variants.get(variant as usize).map_or(&[][..], |v| &v.fields);
                fields.iter().map(|field| self.with(field.ty, t)).collect()
            }
            _ => vec![],
        }
    }
    fn count(&self, length: T) -> Option<u32> {
        let K::Value(text) = self.k(length) else { return None };
        let texts = self.w.global().texts.lock().expect("no thread died with it");
        u32::from_str_radix(texts.1[text as usize].split('/').next()?, 16).ok()
    }
    fn in_order(&mut self, parts: &[T]) -> Option<(Layout, Vec<u32>)> {
        let laid = parts.iter().map(|part| self.layout(*part)).collect::<Option<Vec<_>>>()?;
        let mut order: Vec<usize> = (0..parts.len()).collect();
        order.sort_by_key(|n| std::cmp::Reverse(laid[*n].align));
        let (mut size, mut align, mut offsets) = (0u32, 1, vec![0; parts.len()]);
        for n in order {
            offsets[n] = size.next_multiple_of(laid[n].align);
            size = offsets[n].saturating_add(laid[n].size);
            align = align.max(laid[n].align);
        }
        Some((Layout { size: size.checked_next_multiple_of(align).unwrap_or(u32::MAX), align }, offsets))
    }
    fn layout(&mut self, t: T) -> Laid {
        if let Some(laid) = self.sizes.get(&t) {
            return *laid;
        }
        // One that holds itself stands behind a pointer, so nobody comes back here with it.
        let laid = self.find_layout(t);
        self.sizes.insert(t, laid);
        laid
    }
    fn find_layout(&mut self, t: T) -> Laid {
        let word = |size: u32| Some(Layout { size, align: size.clamp(1, 8) });
        match self.k(t) {
            K::Prim(p) => word(match p {
                0 | 4 | 10 => 1,
                5 | 11 | 16 => 2,
                1 | 6 | 12 | 17 => 4,
                8 | 14 | 19 => 16,
                prim::STR | prim::NEVER => 0,
                _ => 8,
            }),
            K::Ref(_) | K::Ptr(_) => {
                let to = *self.terms.kids(t).last()?;
                Some(Layout { size: if self.is_unsized(to) { 16 } else { 8 }, align: 8 })
            }
            K::FnPtr(..) => word(8),
            K::FnDef(_) => word(0),
            K::Array => {
                let kids = self.kids(t);
                let (of, count) = (self.layout(kids[0])?, self.count(kids[1])?);
                Some(Layout { size: of.size.saturating_mul(count), align: of.align })
            }
            K::Tuple | K::Closure(_) => {
                let parts = self.parts(t, 0);
                Some(self.in_order(&parts)?.0)
            }
            K::Adt(d) => {
                let count = self.w.adt(AdtId(d.0)).variants.len() as u32;
                let mut whole = Layout { size: 0, align: 1 };
                for variant in 0..count {
                    let parts = self.parts(t, variant);
                    let one = self.in_order(&parts)?.0;
                    whole = Layout { size: whole.size.max(one.size), align: whole.align.max(one.align) };
                }
                if count > 1 && !self.has_niche(t) {
                    whole.size = whole.size.saturating_add(whole.align);
                }
                Some(whole)
            }
            _ => None,
        }
    }
    /// Of two variants, one without fields, and the other begins with a pointer that is never null.
    fn has_niche(&mut self, t: T) -> bool {
        let mut first = [self.parts(t, 0), self.parts(t, 1)];
        first.sort_by_key(|parts| parts.len());
        let K::Adt(d) = self.k(t) else { return false };
        self.w.adt(AdtId(d.0)).variants.len() == 2
            && first[0].is_empty()
            && first[1]
                .first()
                .is_some_and(|part| matches!(self.k(*part), K::Ref(_) | K::FnPtr(..)))
    }
    fn is_plain_enum(&self, t: T) -> bool {
        let K::Adt(d) = self.k(t) else { return false };
        let adt = self.w.adt(AdtId(d.0));
        adt.is_enum && adt.variants.iter().all(|v| v.fields.is_empty())
    }
    fn has_drop(&self, d: D) -> bool {
        self.w.w.index.by.contains_key(&(D(self.w.lang.drop.0), K::Adt(d)))
    }
    fn drops(&mut self, t: T, depth: u32) -> bool {
        if let Some(drops) = self.dropped.get(&t) {
            return *drops;
        }
        let drops = self.find_drops(t, depth);
        self.dropped.insert(t, drops);
        drops
    }
    fn find_drops(&mut self, t: T, depth: u32) -> bool {
        match self.k(t) {
            K::Prim(_) | K::Ref(_) | K::Ptr(_) | K::FnPtr(..) | K::FnDef(_) => false,
            K::Array | K::Slice => {
                let of = self.terms.kid(t, 0);
                self.drops(of, depth)
            }
            K::Adt(d) => {
                let count = self.w.adt(AdtId(d.0)).variants.len() as u32;
                self.has_drop(d)
                    || depth > 6
                    || (0..count).any(|v| self.parts(t, v).into_iter().any(|part| self.drops(part, depth + 1)))
            }
            K::Tuple | K::Closure(_) => self.parts(t, 0).into_iter().any(|part| self.drops(part, depth + 1)),
            _ => true,
        }
    }
    fn new_object(&mut self, bytes: &[u8]) -> u32 {
        self.bytes.extend_from_slice(bytes);
        self.objects += 1;
        self.objects
    }
}

impl Target for Layouts<'_> {
    fn known(&self) -> Known {
        self.known
    }
    fn ty(&mut self, t: T, _: &[u8]) -> Res<Option<Ty>> {
        let is_lifetime =
            matches!(self.k(t), K::Erased | K::Static | K::Named(_) | K::LVar(_) | K::Bound(..) | K::Place(_));
        Ok((!is_lifetime).then_some(ty(t)))
    }
    fn row(&mut self, of: Ty) -> Res<Row> {
        let t = term(of);
        let laid = self.layout(t);
        let (mut class, mut scalar, mut passing, mut count) = (Class::Memory, 0, Passing::ByAddress, 0);
        let mut set = |c: Class, s: u8| (class, scalar) = (c, s);
        let form = match self.k(t) {
            K::Prim(p) => {
                match p {
                    0 => set(Class::One, 8),
                    1 => set(Class::One, 8 | 2),
                    prim::STR => {}
                    prim::NEVER => set(Class::Unit, 0),
                    8 | 14 | 16 | 19 => {}
                    9 => set(Class::One, 8 | 4 | 3),
                    prim::USIZE => set(Class::One, 8 | 3),
                    17 => set(Class::One, 16 | 8 | 2),
                    18 => set(Class::One, 16 | 8 | 3),
                    p if p < prim::U8 => set(Class::One, 8 | 4 | (p - prim::I8)),
                    p => set(Class::One, 8 | (p - prim::U8)),
                }
                if p == prim::STR { Form::Unsized } else { Form::Other }
            }
            K::Ref(_) | K::Ptr(_) => {
                let wide = laid.is_some_and(|laid| laid.size == 16);
                set(if wide { Class::Two } else { Class::One }, 8 | 3);
                Form::Pointer
            }
            K::FnPtr(..) => {
                set(Class::One, 8 | 3);
                Form::FnPointer
            }
            K::FnDef(_) => {
                set(Class::Unit, 0);
                Form::FnName
            }
            K::Tuple if self.terms.kids(t).is_empty() => {
                set(Class::Unit, 0);
                Form::Fields
            }
            K::Tuple => Form::Fields,
            K::Closure(_) => {
                if self.parts(t, 0).is_empty() {
                    set(Class::Unit, 0);
                }
                Form::Closure
            }
            K::Array => {
                let length = self.terms.kid(t, 1);
                match self.count(length) {
                    Some(n) => {
                        count = n;
                        Form::Array
                    }
                    None => Form::OpenArray,
                }
            }
            K::Slice => Form::Slice,
            K::Dyn => Form::Unsized,
            K::Adt(d) if d.0 == self.w.lang.box_.0 => {
                let of = self.terms.kid(t, 0);
                passing = if laid.is_some() {
                    Passing::OneRegister
                } else {
                    Passing::ByInstance
                };
                Form::Box { offset: 0, wide: self.is_unsized(of) }
            }
            K::Adt(d) => {
                let adt = self.w.adt(AdtId(d.0));
                count = adt.variants.len() as u32;
                if self.is_plain_enum(t) && count > 0 {
                    set(if count == 1 { Class::Unit } else { Class::One }, 8);
                } else if !adt.is_enum && adt.variants[0].fields.len() == 1 {
                    let part = self.parts(t, 0)[0];
                    passing = match self.k(part) {
                        K::Prim(prim::STR) | K::Slice => Passing::ByAddress,
                        K::Prim(_) | K::Ref(_) | K::Ptr(_) => match self.layout(part) {
                            Some(Layout { size: 16, .. }) => Passing::TwoRegisters,
                            _ => Passing::OneRegister,
                        },
                        K::Param(_) => Passing::ByInstance,
                        _ => Passing::ByAddress,
                    };
                }
                if self.is_unsized(t) {
                    Form::Unsized
                } else if adt.is_enum {
                    Form::Enum
                } else {
                    Form::Fields
                }
            }
            _ => {
                passing = Passing::ByInstance;
                Form::Param
            }
        };
        let drops = self.drops(t, 0);
        // As in the compiler: what a closure holds is laid out once all closures are known.
        let laid = laid.is_some() && form != Form::Closure;
        Ok(Row { ty: of, form, class, scalar, passing, laid, packed: false, drops, count })
    }
    fn inner(&mut self, of: Ty) -> Res<Ty> {
        let t = term(of);
        let kids = self.terms.kids(t);
        Ok(ty(match self.k(t) {
            K::Ref(_) => kids[1],
            _ => kids[0],
        }))
    }
    fn is_mut(&mut self, pointer: Ty) -> bool {
        matches!(self.k(term(pointer)), K::Ref(true) | K::Ptr(true))
    }
    fn fields(&mut self, of: Ty, variant: u32, out: &mut Vec<Field>) -> Res<()> {
        let parts = self.parts(term(of), variant);
        let offsets = self.in_order(&parts).map_or(vec![0; parts.len()], |(_, offsets)| offsets);
        let list = parts.into_iter().zip(offsets).enumerate();
        out.extend(list.map(|(n, (part, offset))| Field { ty: ty(part), number: n as u32, offset }));
        Ok(())
    }
    fn variants(&mut self, of: Ty) -> Res<Vec<Variant>> {
        let t = term(of);
        let K::Adt(d) = self.k(t) else {
            return Err(Refused::NoSuchPart);
        };
        let count = self.w.adt(AdtId(d.0)).variants.len() as u32;
        let niche = count == 2 && self.has_niche(t);
        let end = self.layout(t).map_or(0, |laid| laid.size.saturating_sub(laid.align));
        let one = |n: u32| {
            let is_full = niche && !self.parts(t, n).is_empty();
            let (tells, at, kind, writes) = if count == 1 {
                (Tells::Always, 0, 0, None)
            } else if niche {
                let is_null = Tells::In { value: 0, count: 1 };
                let is_some = Tells::NotIn { value: 0, count: 1 };
                (if is_full { is_some } else { is_null }, 0, 8 | 3, (!is_full).then_some(0))
            } else {
                (Tells::In { value: n as i64, count: 1 }, end, 8, Some(n as i64))
            };
            Variant { number: n, tells, at, kind, writes }
        };
        Ok((0..count).map(one).collect())
    }
    fn callee(&mut self, id: FnId) -> Res<Callee> {
        let func = self.w.func(id);
        let in_trait = matches!(func.container, Container::Trait(_));
        let is_clone =
            func.container == Container::Trait(self.w.lang.clone) && self.w.symbols.text(func.name) == "clone";
        Ok(Callee {
            number: id.0,
            generic: func.generics.kinds.iter().any(|kind| *kind != b'r'),
            is_clone,
            told: in_trait.then_some(derust_lower::ir::told::MAYBE_CALL),
        })
    }
    fn call_by(&mut self, method: FnId) -> CallBy {
        match self.w.symbols.text(self.w.func(method).name) {
            "call" => CallBy::Shared,
            "call_mut" => CallBy::Mut,
            _ => CallBy::Once,
        }
    }
    fn fn_named(&mut self, of: Ty) -> Res<(Callee, Vec<Ty>)> {
        let K::FnDef(d) = self.k(term(of)) else {
            return Err(Refused::NoSuchKind);
        };
        let callee = self.callee(FnId(d.0))?;
        let mut args = vec![];
        for kid in self.kids(term(of)) {
            args.extend(self.ty(kid, &[])?);
        }
        Ok((callee, args))
    }
    fn constant(&mut self, id: ConstId, args: &[Ty], _: Ty) -> Res<Constants> {
        Ok(if self.w.const_(id).is_static {
            Constants::Static(id.0)
        } else if args.is_empty() {
            Constants::Object(id.0, 0)
        } else {
            Constants::Late(id.0, args[0].0)
        })
    }
    fn float(&mut self, text: Symbol, _: Ty) -> Res<i64> {
        let text = self.w.symbols.text(text).replace('_', "");
        let text = text.trim_end_matches("f32").trim_end_matches("f64");
        Ok(text.parse::<f64>().map_err(|_| Refused::Literal)?.to_bits() as i64)
    }
    fn text(&mut self, text: Symbol) -> Res<(u32, Option<u32>)> {
        let w = self.w;
        Ok(match w.symbols.literal(text) {
            Literal::Str(s) => (self.new_object(s.as_bytes()), Some(s.len() as u32)),
            Literal::ByteStr(s) => (self.new_object(s), None),
            _ => return Err(Refused::Literal),
        })
    }
    fn object(&mut self, _: Ty, bytes: Vec<u8>, _: Vec<(u32, u32)>) -> u32 {
        self.new_object(&bytes)
    }
    fn size(&mut self, of: Ty) -> u32 {
        self.layout(term(of)).map_or(0, |laid| laid.size)
    }
    fn array(&mut self, of: Ty, _: u32) -> Ty {
        // Hardly ever asked for: as a slice it has the same elements.
        ty(self.w.global().mk(K::Slice, &[term(of)]))
    }
    fn tuple(&mut self, of: &[Ty]) -> Ty {
        let kids: Vec<T> = of.iter().map(|ty| term(*ty)).collect();
        ty(self.w.global().mk(K::Tuple, &kids))
    }
    fn format(&mut self, text: Symbol, args: &[Ty]) -> Res<(u32, Result<Vec<FormatArg>, u32>)> {
        let w = self.w;
        let bytes = match w.symbols.literal(text) {
            Literal::Str(s) => s.as_bytes(),
            _ => return Err(Refused::Literal),
        };
        let object = self.new_object(bytes);
        if args.is_empty() {
            return Ok((object, Err(bytes.len() as u32)));
        }
        let show = |(arg, by): (usize, &Ty)| FormatArg::Show { arg: arg as u32, by: *by };
        Ok((object, Ok(args.iter().enumerate().map(show).collect())))
    }
    fn format_args(&mut self, _: u32) -> Ty {
        ty(self.argument)
    }
    fn closures(&mut self, code: &Code, _: &[u8]) -> Res<()> {
        self.closures.clear();
        self.closures.resize(code.fns.len(), self.w.w.unit);
        for x in code.fns.iter().flat_map(|f| &f.insts).filter(|x| x.op == Op::Closure) {
            self.closures[x.a as usize] = x.ty;
        }
        Ok(())
    }
    fn closure(&mut self, id: ClosureId) -> Ty {
        ty(self.closures[id.index()])
    }
}

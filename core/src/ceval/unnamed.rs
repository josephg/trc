//! Constants without a name: lengths of arrays, discriminants and constant arguments.
use super::{machine::Destination, place::Place, *};
use derust_body::items::Value;

/// A parameter `T`, and the type that stands for it.
#[derive(Clone, Copy)]
pub struct TypeParam {
    pub name: u32,
    pub ty: Ty,
}
/// What a constant without a name may use of the item around it.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub self_ty: Ty,
    /// The trait of the impl, and its arguments.
    pub own: Option<TraitId>,
    pub owna: Ty,
    /// The type parameters in scope. Only the `n` of `[x; n]` may name them.
    pub params: &'a [TypeParam],
    /// What holds for these, with all that follows from it.
    pub bounds: &'a [Bound],
}
impl Around<'_> {
    pub fn of_type(self_ty: Ty) -> Self {
        Around { self_ty, own: None, owna: Ty::NONE, params: &[], bounds: &[] }
    }
}

/// The expression at token `p`, of type `ty`, in the scope of an item.
#[derive(Clone, Copy)]
pub struct Unnamed<'a> {
    pub p: u32,
    pub module: ModId,
    pub around: Around<'a>,
    pub ty: Ty,
    /// It is a single operand, so what is behind it does not belong to it.
    pub is_operand: bool,
}
impl Unnamed<'_> {
    /// Its value, of a scalar type, and the position after it.
    pub fn number(&self, g: &G) -> (i128, u32) {
        let _apart = apart();
        let (mut fx, v, behind) = self.read(g);
        let is_run = fx.b.insts.iter().any(|i| i.op() != op::NOP);
        // Else it is known without running anything.
        let v = v.filter(|_| !is_run).map(|v| v as i128).unwrap_or_else(|| {
            let value = self.run(g, &mut fx);
            if wide::is_wide(self.ty) {
                wide_at(value) as i128
            } else {
                value.scalar(0, g.layout(self.ty).kind) as i128
            }
        });
        (v, behind)
    }
    /// What it takes to run it, the value if that is known already, and the position after it.
    fn read<'g>(&self, g: &'g G) -> (Evaluator<'g>, Option<i64>, u32) {
        let mut fx = Evaluator::new(g);
        let behind;
        fx.reset();
        if self.module < g.root.peek() {
            fx.drops_on();
        }
        (fx.p, fx.module, fx.cmode, fx.kctx, fx.inner) = (self.p, self.module, true, true, true);
        fx.enter_around(&self.around);
        let v = fx.const_init(self.ty, self.is_operand);
        behind = fx.p;
        fx.finish();
        (fx, v, behind)
    }
    fn run<'g>(&self, g: &'g G, fx: &mut Fx) -> Place<'g> {
        let o = turn::outer(g, || run_read(g, fx, self.p, Destination::Fresh));
        valid::check(g, self.ty, o, self.p);
        Place::whole(g, o, self.ty)
    }
}

/// The constant argument of type `ty` that an expression in a body of `module` is, which the door has as `body`.
pub fn value_of_text(
    g: &G,
    module: ModId,
    body: derust_body::items::BodyId,
    text: &mut derust_body::token::Text,
    ty: Ty,
) -> Ty {
    // `const N: <u8 as Trait>::Name`
    let ty = if g.hasp(ty) { ty } else { g.subst(ty, &[]) };
    let _apart = apart();
    let at = text.toks.first().map_or(0, |tok| tok.at);
    let mut fx = Evaluator::new(g);
    fx.reset();
    (fx.p, fx.module, fx.cmode, fx.kctx, fx.inner) = (at, module, true, true, true);
    fx.expanded_const(at, body, text);
    fx.finish();
    let o = turn::outer(g, || run_read(g, &mut fx, at, Destination::Fresh));
    valid::check(g, ty, o, at);
    argument(Place::whole(g, o, ty), at, 0)
}

/// As long as this lives, what this thread reads is of no constant or fn that has a name.
fn apart() -> (crate::pre::Reading, Shown) {
    (crate::pre::Reading::none(), Shown::set(false))
}

/// The value of an `i128` or `u128` that is a constant argument.
pub fn wide_of(g: &G, v: Ty) -> u128 {
    match g.itself(v) {
        Some(Tk::Val(_, bits)) => bits,
        _ => unreachable!("no number: {}", g.tyname(v)),
    }
}
/// The value of const `c` for these arguments, for who compares patterns.
pub fn as_pattern(g: &G, c: ConstId, args: Ty) -> Value {
    let ty = g.subst(type_of(g, c), g.tuple_of(args));
    tree(Place::whole(g, obj(g, inst(g, c, args)), ty), 0)
}
fn tree(value: Place, deep: u32) -> Value {
    let (g, ty) = (value.g, value.ty);
    let elements =
        |of: Place, n: u32, el: Ty| Value::Elements((0..n).map(|i| tree(of.element(i, el), deep + 1)).collect());
    // A constant may lead to itself, by a static.
    if deep > 200 {
        return Value::Other;
    }
    if mods(ty) != 0 {
        let (kind, to) = g.deref(ty);
        let behind = match value.address(0) {
            _ if kind != REF => return Value::Other,
            Some((x, at)) => Place { g, ob: g.ob(x as usize), at, ty: to },
            // Any number will do for what has no bytes.
            None if !g.no_size(to) && g.layout(to).size == 0 => Place::nowhere(g, to),
            None => return Value::Other,
        };
        // One from an `extern` block has no bytes.
        let is_changeable = |c: ConstId| g.consts[c].kind == ConstKind::StaticMut || behind.ob.bytes.is_empty();
        if !g.no_size(to) && behind.ob.own.is_some_and(is_changeable) {
            return Value::Changeable;
        }
        return Value::One(vec![match g.kind(to) {
            _ if to == t::STR => return Value::Other,
            Tk::Slice(el) if mods(to) == 0 => elements(behind, value.word(g.pw, g.pw) as u32, el),
            _ if g.no_size(to) => return Value::Other,
            _ => tree(behind, deep + 1),
        }]);
    }
    if ty == t::UNIT {
        return Value::One(vec![]);
    }
    if wide::is_wide(ty) {
        let bits = wide_at(value);
        return Value::Number(if ty == t::U128 { bits ^ 1 << 127 } else { bits }.cast_signed());
    }
    if ty == t::BOOL || ty == t::CHAR || is_int(ty) {
        let bits = value.scalar(0, g.layout(ty).kind);
        return Value::Number(if is_signed(ty) {
            bits.into()
        } else {
            bits.cast_unsigned().into()
        });
    }
    match g.itself(ty) {
        Some(Tk::Array(el, n)) => return elements(value, n.or_many(), el),
        Some(Tk::Tuple(..)) => {}
        _ if g.adt(ty).is_some_and(|a| a.repr & crate::attr::UNION == 0) => {}
        _ => return Value::Other,
    }
    let is = g.adt(ty).filter(|a| a.is_enum()).map(|a| {
        let only = (a.nvariants == 1).then_some(a.variants);
        (
            only.or_else(|| value.variant())
                .expect("the value of a constant is one of its type"),
            a.variants,
        )
    });
    let fields = g.all_fields(ty).into_iter().filter(|f| f.0 == is.map(|is| is.0));
    let parts = fields
        .map(|(_, i, of)| tree(value.part(g.field_off(ty, i) as u32, of), deep + 1))
        .collect();
    match is {
        Some((variant, first)) => Value::Variant(variant.behind(first), parts),
        None => Value::One(parts),
    }
}
fn wide_at(value: Place) -> u128 {
    value.word(0, 8) as u128 | (value.word(8, 8) as u128) << 64
}
/// `value` as a constant argument, for the one at `tk`. It is so `deep` in that.
fn argument(value: Place, tk: u32, deep: u32) -> Ty {
    if deep > 200 {
        fail(tk, "constant cannot be used as pattern: it contains itself, or is nested too deeply");
    }
    let (g, ty) = (value.g, value.ty);
    let list = |l: Vec<Ty>| g.val128(ty, g.intern_tuple(&l).bits().into());
    let elements =
        |of: Place, n: u32, el: Ty| list((0..n).map(|i| argument(of.element(i, el), tk, deep + 1)).collect());
    if mods(ty) != 0 {
        let (kind, to) = g.deref(ty);
        // That is an error where the parameter is declared.
        if kind != REF {
            return g.val(ty, value.word(0, g.pw) as i64);
        }
        let behind = match value.address(0) {
            Some((x, at)) => Place { g, ob: g.ob(x as usize), at, ty: to },
            None => Place::nowhere(g, to),
        };
        let n = || value.word(g.pw, g.pw) as u32;
        return match g.kind(to) {
            _ if to == t::STR => elements(behind, n(), t::U8),
            Tk::Slice(el) if mods(to) == 0 => elements(behind, n(), el),
            _ => list(vec![argument(behind, tk, deep + 1)]),
        };
    }
    if wide::is_wide(ty) {
        return g.val128(ty, wide_at(value));
    }
    let kind = g.layout(ty).kind;
    if is_ordinal(ty) || kind != 0 && g.is_cenum(ty) {
        return g.val(ty, value.scalar(0, kind));
    }
    if let Some(Tk::Array(el, n)) = g.itself(ty) {
        return elements(value, n.or_many(), el);
    }
    let is = g.adt(ty).filter(|a| a.is_enum()).map(|a| {
        if a.nvariants == 1 {
            a.variants
        } else {
            value.variant().unwrap()
        }
    });
    let fields = g.all_fields(ty).into_iter().filter(|f| f.0 == is);
    let fields = fields.map(|(_, i, of)| argument(value.part(g.field_off(ty, i) as u32, of), tk, deep + 1));
    list(is.map(|v| g.val(t::U32, v.bits() as i64)).into_iter().chain(fields).collect())
}

/// An object with the value that `argument` made `value` of: the way back.
pub(super) fn object_of_argument(g: &G, ty: Ty, value: Ty) -> u32 {
    let layout = g.layout(ty);
    let mut ob = Obj::constant(vec![0; layout.size as usize], 1 << layout.lg);
    put_argument(g, &mut ob, 0, ty, value);
    ob.relocs.sort_unstable();
    g.new_obj(ob)
}
/// Writes it to byte `at`.
fn put_argument(g: &G, ob: &mut Obj, at: u32, ty: Ty, value: Ty) {
    let Some(Tk::Val(_, parts)) = g.itself(value) else {
        unreachable!("a constant argument is a value")
    };
    let parts = parts as u32;
    let mut put = |off: u32, bytes: &[u8]| {
        let start = (at + off) as usize;
        ob.bytes[start..start + bytes.len()].copy_from_slice(bytes)
    };
    if mods(ty) == 0 && wide::is_wide(ty) {
        return put(0, &wide_of(g, value).to_le_bytes());
    }
    let kind = if mods(ty) == 0 { g.layout(ty).kind } else { 0 };
    if is_ordinal(ty) || kind != 0 && g.is_cenum(ty) {
        return put(0, &g.num(value).to_le_bytes()[..g.layout(ty).size as usize]);
    }
    if mods(ty) != 0 && g.deref(ty).0 != REF {
        return put(0, &g.num(value).to_le_bytes()[..g.pw as usize]);
    }
    let parts = g.tuple_of(Ty::of_bits(parts));
    if mods(ty) != 0 {
        let to = g.deref(ty).1;
        // What is behind it lies in an object of its own.
        let element = match g.kind(to) {
            _ if to == t::STR => Some(t::U8),
            Tk::Slice(el) if mods(to) == 0 => Some(el),
            _ => None,
        };
        let behind = match element {
            Some(el) => {
                put(g.pw, &(parts.len() as u64).to_le_bytes()[..g.pw as usize]);
                let layout = g.layout(el);
                let mut all = Obj::constant(vec![0; layout.size as usize * parts.len()], 1 << layout.lg);
                for (i, part) in (0..).zip(parts) {
                    put_argument(g, &mut all, i * layout.size, el, *part);
                }
                all.relocs.sort_unstable();
                g.new_obj(all)
            }
            None => object_of_argument(g, to, parts[0]),
        };
        ob.relocs.push((at, behind, 0));
        return;
    }
    if let Some(Tk::Array(el, _)) = g.itself(ty) {
        let size = g.layout(el).size;
        for (i, part) in (0..).zip(parts) {
            put_argument(g, ob, at + i * size, el, *part);
        }
        return;
    }
    let (is, parts) = if g.adt(ty).is_some_and(|a| a.is_enum()) {
        let (variant, parts) = parts.split_first().expect("the variant comes first");
        (Some(VariantId::at(g.num(*variant) as u32)), parts)
    } else {
        (None, parts)
    };
    let fields = g.all_fields(ty).into_iter().filter(|f| f.0 == is);
    for ((_, i, of), part) in fields.zip(parts) {
        put_argument(g, ob, at + g.field_off(ty, i) as u32, of, *part);
    }
    if let Some((off, kind, mark, behind)) = is.and_then(|variant| g.says(ty, variant)) {
        let mut put = |off: u32, bytes: &[u8]| {
            let start = (at + off) as usize;
            ob.bytes[start..start + bytes.len()].copy_from_slice(bytes)
        };
        put(off, &mark.to_le_bytes()[..1 << (kind & 3)]);
        if let Some(behind) = behind {
            put(off + 8, &behind.to_le_bytes())
        }
    }
}

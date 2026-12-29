//! Operators. Only core computes with pointers in constants: it compares and aligns them, and takes their difference.
use super::*;
use crate::{
    fx::{
        intrin::{fold_ror, fold_un},
        wide::native,
    },
    routines::UMULH,
};

impl Machine<'_> {
    /// `x o y`, of operands of type `ty`. `wraps`: a shift by too much takes the low bits.
    pub fn binary(&mut self, o: Op, x: Value, y: Value, ty: Ty, wraps: bool) -> Value {
        if let (Some(a), Some(mut b)) = (x.as_number(), y.as_number()) {
            let kind = self.g.layout(ty).kind;
            if wraps && matches!(o, op::SHL | op::SHR) {
                b &= (8 << (kind & 3)) - 1;
            }
            return Value::number(fold(o, a, b, kind).unwrap_or_else(|| self.no_result(o, a, b, ty)));
        }
        // `x | 0` and `x + 0` copy a local, see `Fx::safe`.
        if matches!(o, op::OR | op::WADD) && y.as_number() == Some(0) {
            return x;
        }
        for v in [x, y] {
            if !v.is_whole() {
                self.not_whole(v);
            }
        }
        let result = match (x, y) {
            (Value::Pointer(x), Value::Pointer(y)) => self.two_pointers(o, x, y).map(Value::number),
            (Value::Pointer(p), n) => self.pointer_and_number(o, p, n.bits(), ty, true),
            (n, Value::Pointer(p)) => self.pointer_and_number(o, p, n.bits(), ty, false),
            _ => unreachable!("one of them is no number"),
        };
        result.unwrap_or_else(|| self.bad("pointers cannot be compared or computed with in constants"))
    }
    /// An operator overflows for these numbers, or divides by 0.
    #[cold]
    fn no_result(&mut self, o: Op, a: i64, b: i64, ty: Ty) -> i64 {
        let g = self.g;
        self.overflow(|| unfolded(o, a, b, g.layout(ty).kind, &g.tyname(ty)))
    }
    fn two_pointers(&self, o: Op, x: Pointer, y: Pointer) -> Option<i64> {
        let is_same_target = x.to == y.to;
        let are_objects = x.to.is_object() && y.to.is_object();
        Some(match o {
            op::EQ | op::NE if is_same_target => ((x.at == y.at) == (o == op::EQ)) as i64,
            // Such as the names of two types in a `TypeId`.
            op::EQ | op::NE if are_objects => (o == op::NE) as i64,
            // One half of a comparison of two of them as `u128`.
            op::XOR if x.is_same(y) => 0,
            op::XOR if are_objects => 1,
            // Those to different targets have some order.
            op::LT | op::GT | op::LE | op::GE => {
                let rank = |p: Pointer| p.to.rank() << 32 | p.at as u32 as i64;
                fold(o, rank(x), rank(y), KPTR)?
            }
            op::SUB | op::WSUB if is_same_target => x.at - y.at,
            _ => return None,
        })
    }
    /// `is_left`: the pointer is on the left.
    fn pointer_and_number(&self, o: Op, p: Pointer, n: i64, ty: Ty, is_left: bool) -> Option<Value> {
        match o {
            op::EQ | op::NE => {
                self.not_at(p, n);
                Some(Value::number((o == op::NE) as i64))
            }
            // To a multiple of an alignment that the target has, or an offset in it.
            op::AND if is_left => {
                let mask = if self.g.layout(ty).kind & 3 == 2 {
                    n as i32 as i64
                } else {
                    n
                };
                let is_aligning = mask < 0 && mask & (mask - 1) == mask << 1;
                (is_aligning && self.align_of(p.to) as i64 >= -mask)
                    .then_some(Value::Pointer(Pointer { at: p.at & n, ..p }))
            }
            op::WADD => Some(Value::Pointer(Pointer { at: p.at.wrapping_add(n), ..p })),
            // So a register is copied.
            op::OR if n == 0 => Some(Value::Pointer(p)),
            _ => None,
        }
    }

    /// All operators but those with two operands of one type.
    pub fn compute(&mut self, f: &Frame, i: &Inst, ty: Ty) -> Value {
        let g = self.g;
        let kind = g.layout(ty).kind;
        let bits = 8 << (kind & 3);
        if i.op() == op::BITS {
            return self.reinterpret(self.get(f, i.a), kind);
        }
        // Is an address aligned? The access itself will tell.
        if i.op() == op::ROR && self.get(f, i.a).as_pointer().is_some() {
            return Value::number(1);
        }
        let v = self.number(f, i.a);
        Value::number(match i.op() {
            op::NEG if kind & FL != 0 => v ^ 1 << (bits - 1),
            op::NEG => fold(op::SUB, 0, v, kind).unwrap_or_else(|| self.no_result(op::NEG, v, 0, ty)),
            op::WNEG => wrap(v.wrapping_neg(), kind),
            op::NOT => wrap(!v, kind),
            op::CAST if i.b == t::BOOL.bits() => self.condition(f, i.a) as i64,
            op::CAST if self.get(f, i.a).as_pointer().is_some() => {
                self.bad("pointers cannot be cast to integers during const eval")
            }
            op::CAST => fcast(v, g.layout(f.ty_of(g, i.b)).kind, kind),
            op::UN => fold_un(i.b, v, kind),
            op::ROR => fold_ror(v, self.number(f, i.b), kind),
            op::UMULH => {
                let factors = [v as u64 as u128, self.number(f, i.b) as u64 as u128];
                native(UMULH, &factors).expect("it has a result for all numbers") as i64
            }
            o => unreachable!("{o:?} computes nothing"),
        })
    }
    /// The same bits as a scalar of this kind. They need not be set.
    fn reinterpret(&self, v: Value, kind: u8) -> Value {
        let bytes = 1 << (kind & 3);
        match v {
            Value::Piece(..) => v,
            Value::Number { v, unset } if unset != 0 => Value::Number { v, unset: unset & (u8::MAX >> (8 - bytes)) },
            _ if kind & FL != 0 => Value::number(v.bits() & (u64::MAX >> (64 - 8 * bytes)) as i64),
            _ => Value::number(wrap(v.bits(), kind)),
        }
    }
}

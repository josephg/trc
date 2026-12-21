//! Evaluation of checked constant expressions.
use crate::ast::*;
use crate::program::{ConstVal, Def, Program};
use crate::typeck::{Body, Target};
use crate::types::*;
use crate::util::*;
use std::rc::Rc;

pub fn eval(p: &mut Program, body: &Body, e: &Expr) -> Res<ConstVal> {
    let node = body.nodes[e.id as usize];
    let v = eval_kind(p, body, e)?;
    if !node.unsize {
        return Ok(v);
    }
    let array = p.types.pointee(node.ty);
    let TyKind::Array(_, len) = *p.types.kind(array) else { unreachable!() };
    Ok(match v {
        ConstVal::Bytes(s) => ConstVal::Bytes(s),
        ConstVal::Ref(v, t, _) => ConstVal::Ref(v, t, Some(len)),
        _ => unreachable!(),
    })
}

fn int(p: &mut Program, body: &Body, e: &Expr) -> Res<i128> {
    match eval(p, body, e)? {
        ConstVal::Int(v) => Ok(v),
        _ => bail!(e.pos, "unsupported constant expression"),
    }
}
fn list(p: &mut Program, body: &Body, es: &[Expr]) -> Res<Rc<[ConstVal]>> {
    es.iter().map(|e| eval(p, body, e)).collect()
}
fn deref(p: &Program, mut v: ConstVal, derefs: u8, pos: u32) -> Res<ConstVal> {
    for _ in 0..derefs {
        v = match v {
            ConstVal::Ref(v, ..) => (*v).clone(),
            ConstVal::Bytes(s) => ConstVal::Agg(p.strs[s as usize].iter().map(|&b| ConstVal::Int(b as i128)).collect()),
            _ => bail!(pos, "unsupported constant expression"),
        };
    }
    Ok(v)
}
/// Truncates to the type, keeping its signedness.
pub fn wrap(t: IntTy, v: i128) -> i128 {
    let bits = t.size() * 8;
    if t.signed() { v << (128 - bits) >> (128 - bits) } else { v & ((1 << bits) - 1) }
}

fn eval_kind(p: &mut Program, body: &Body, e: &Expr) -> Res<ConstVal> {
    let node = body.nodes[e.id as usize];
    let pos = e.pos;
    let agg = |target, fields| match target {
        Target::Def(Def::Variant(_, v)) => ConstVal::Variant(v, fields),
        _ => ConstVal::Agg(fields),
    };
    Ok(match &e.kind {
        ExprKind::Int(v, _) => ConstVal::Int(node.ty.as_int().map_or(*v as i128, |t| wrap(t, *v as i128))),
        ExprKind::Bool(b) => ConstVal::Int(*b as i128),
        ExprKind::Char(c) => ConstVal::Int(*c as i128),
        ExprKind::Byte(b) => ConstVal::Int(*b as i128),
        ExprKind::Str(s) => ConstVal::Str(*s),
        ExprKind::ByteStr(s) => ConstVal::Bytes(*s),
        ExprKind::Ident(_) | ExprKind::Path(_) => match node.target {
            Target::Def(Def::Const(id)) => p.const_value(id, pos)?,
            Target::Def(Def::IntLimit(i, max)) => ConstVal::Int(if max { i.max() } else { i.min() }),
            t => agg(t, Rc::new([])),
        },
        ExprKind::Call(callee, args) => match body.nodes[callee.id as usize].target {
            Target::Int(v) => ConstVal::Int(v as i128),
            t => agg(t, list(p, body, args)?),
        },
        ExprKind::Struct(lit) if lit.base.is_none() => {
            let TyKind::Adt(adt) = *p.types.kind(node.ty) else { unreachable!() };
            let mut fields = vec![ConstVal::Int(0); lit.fields.len()];
            for f in &lit.fields {
                let Target::Field(i) = body.nodes[f.id as usize].target else { unreachable!() };
                fields[i as usize] = eval(p, body, &f.expr)?;
            }
            if p.adts[adt as usize].is_enum() { agg(node.target, fields.into()) } else { ConstVal::Agg(fields.into()) }
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => ConstVal::Agg(list(p, body, es)?),
        ExprKind::Repeat(v, _) => {
            let TyKind::Array(_, n) = *p.types.kind(node.ty) else { unreachable!() };
            ConstVal::Repeat(Rc::new(eval(p, body, v)?), n)
        }
        ExprKind::Unary(UnOp::Neg, v) => {
            let v = if let ExprKind::Int(v, _) = v.kind { v as i128 } else { int(p, body, v)? };
            in_range(node.ty, -v, pos)?
        }
        ExprKind::Unary(UnOp::Not, v) => {
            let v = int(p, body, v)?;
            ConstVal::Int(node.ty.as_int().map_or(1 - v, |t| wrap(t, !v)))
        }
        ExprKind::Binary(op, a, b) => {
            let x = int(p, body, a)?;
            match op {
                BinOp::AndAnd if x == 0 => return Ok(ConstVal::Int(0)),
                BinOp::OrOr if x == 1 => return Ok(ConstVal::Int(1)),
                _ => {}
            }
            let y = int(p, body, b)?;
            if op.is_cmp() {
                return Ok(ConstVal::Int(compare(*op, x, y) as i128));
            }
            let bits = node.ty.as_int().map_or(1, |t| t.size() * 8) as i128;
            let v = match op {
                BinOp::Add => x + y,
                BinOp::Sub => x - y,
                BinOp::Mul => x.saturating_mul(y),
                BinOp::Div | BinOp::Rem => {
                    if y == 0 {
                        bail!(pos, "division by zero in constant");
                    }
                    in_range(node.ty, x / y, pos)?;
                    if *op == BinOp::Div { x / y } else { x % y }
                }
                BinOp::And => x & y,
                BinOp::Or => x | y,
                BinOp::Xor => x ^ y,
                BinOp::AndAnd | BinOp::OrOr => y,
                BinOp::Shl | BinOp::Shr => {
                    if y < 0 || y >= bits {
                        bail!(pos, "shift amount out of range in constant");
                    }
                    let t = node.ty.as_int().unwrap();
                    return Ok(ConstVal::Int(if *op == BinOp::Shl { wrap(t, x << y) } else { x >> y }));
                }
                _ => unreachable!(),
            };
            in_range(node.ty, v, pos)?
        }
        ExprKind::Cast(v, _) => {
            let from = body.nodes[v.id as usize].ty;
            let v = match eval(p, body, v)? {
                ConstVal::Int(v) => v,
                ConstVal::Variant(v, _) => p.layout(from, pos)?.discrs[v as usize] as i128,
                _ => bail!(pos, "unsupported cast in constant"),
            };
            ConstVal::Int(node.ty.as_int().map_or(v, |t| wrap(t, v)))
        }
        ExprKind::Field(base, _) => {
            let base = eval(p, body, base)?;
            let Target::Field(i) = node.target else { unreachable!() };
            match deref(p, base, node.derefs, pos)? {
                ConstVal::Agg(f) => f[i as usize].clone(),
                _ => bail!(pos, "unsupported constant expression"),
            }
        }
        ExprKind::Index(base, index) => {
            let base = eval(p, body, base)?;
            let i = int(p, body, index)?;
            match deref(p, base, node.derefs, pos)? {
                ConstVal::Agg(es) if i < es.len() as i128 => es[i as usize].clone(),
                ConstVal::Repeat(v, n) if i < n as i128 => (*v).clone(),
                ConstVal::Agg(_) | ConstVal::Repeat(..) => bail!(pos, "index out of bounds in constant"),
                _ => bail!(pos, "unsupported constant expression"),
            }
        }
        ExprKind::AddrOf(_, v) => {
            let ty = body.nodes[v.id as usize].ty;
            ConstVal::Ref(Rc::new(eval(p, body, v)?), ty, None)
        }
        _ => bail!(pos, "this expression is not allowed in constants"),
    })
}
fn in_range(t: Ty, v: i128, pos: u32) -> Res<ConstVal> {
    if t.as_int().is_some_and(|t| v < t.min() || v > t.max()) {
        bail!(pos, "overflow in constant expression");
    }
    Ok(ConstVal::Int(v))
}
pub fn compare(op: BinOp, x: i128, y: i128) -> bool {
    match op {
        BinOp::Eq => x == y,
        BinOp::Ne => x != y,
        BinOp::Lt => x < y,
        BinOp::Le => x <= y,
        BinOp::Gt => x > y,
        _ => x >= y,
    }
}

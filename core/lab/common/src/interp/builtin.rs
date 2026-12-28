//! The functions of the library. What one of them holds is in cells of its own, so that a panic in a closure that it
//! calls drops it like anything else.

use super::memory::{Pointer, Value, Where, WhereKind};
use super::{BinOp, Halt, Res, Run, wrong};
use crate::types::{IntTy, Ty, TyKind, Tys};
use crate::world::{Container, FnId};
use std::cmp::Ordering;

const MANY: u64 = 1 << 24;

impl<'a> Run<'a> {
    pub fn builtin(&mut self, id: FnId, env: Tys, args: Vec<Value>) -> Res<Value> {
        let func = self.world.func(id);
        let tys = self.types.list(env).to_vec();
        let owner = match func.container {
            Container::None | Container::Constructor(..) => "",
            Container::Trait(of) => self.world.text(self.world.trait_(of).name),
            Container::Impl(id) => {
                let ty = self.world.impl_(id).self_ty;
                match self.world.types().kind(ty) {
                    TyKind::Adt(adt, _) => self.world.text(self.world.adt(adt).name),
                    TyKind::Int(_) => "int",
                    TyKind::Slice(_) => "slice",
                    TyKind::Str => "str",
                    _ => "",
                }
            }
        };
        // A method of a `dyn Trait`: go on with the type that is really there.
        if let (Container::Trait(_), Some(Value::Dyn(pointer, ty)), Some(TyKind::Dyn(..))) = (func.container, args.first(), tys.first().map(|ty| self.types.kind(*ty))) {
            let env = [&[*ty], &tys[1..]].concat();
            let env = self.types.add_list(&env);
            let this = Value::Ref(pointer.clone());
            return self.call_fn(id, env, std::iter::once(this).chain(args.into_iter().skip(1)).collect());
        }
        let name = self.world.text(func.name);
        let arg_tys: Vec<Ty> = func.params.iter().map(|param| self.import(None, param.ty, env)).collect();
        let base = self.memory.len();
        let held: Vec<(Pointer, Ty)> = args.into_iter().zip(&arg_tys).map(|(value, ty)| (self.memory.push(value), *ty)).collect();
        let mut call = Call { name, owner, tys, held };
        let result = self.library(&mut call);
        // What is left of the arguments and the rest goes in reverse order.
        if matches!(result, Ok(_) | Err(Halt::Panic)) {
            for (pointer, ty) in call.held.into_iter().rev() {
                self.drop_at(&Where::thin(pointer), ty)?;
            }
        }
        self.memory.truncate(base);
        result
    }

    fn library(&mut self, call: &mut Call<'a>) -> Res<Value> {
        let tys = call.tys.clone();
        let name = call.name;
        Ok(match (call.owner, name) {
            ("", "newline") => {
                self.out.push('\n');
                Value::unit()
            }
            ("", "tick") => {
                self.ticks += 1;
                if self.tick == Some(self.ticks) { return Err(Halt::Panic) }
                Value::unit()
            }
            ("", "fail") => return Err(Halt::Panic),
            ("", "drop") => Value::unit(),
            ("", "from_elem") => {
                let n = self.int(call, 1)?;
                if n > MANY { return wrong("a vector that is too long to try") }
                let list = self.new_list(call, tys[0]);
                for _ in 0..n {
                    let one = self.clone_at(&call.at(0), tys[0])?;
                    self.push(&list, one)?;
                }
                self.take(&list)?
            }
            ("Show", "show") => {
                let at = self.behind(call, 0)?;
                self.show(&at, tys[0])?;
                Value::unit()
            }
            ("Clone", "clone") => {
                let at = self.behind(call, 0)?;
                self.clone_at(&at, tys[0])?
            }
            ("Default", "default") => self.default(tys[0])?,
            ("From", "from") => {
                let from = tys[1];
                if from == tys[0] { return self.arg(call, 0) }
                match (self.types.kind(tys[0]), self.arg(call, 0)?) {
                    (TyKind::Int(_) | TyKind::Char, value) => value,
                    (TyKind::Adt(adt, _), value) if adt == self.world.lang.option => some(value),
                    (_, Value::Str(text)) => Value::String(text.to_string()),
                    (_, Value::Int(c)) => Value::String(char::from_u32(c as u32).unwrap_or('?').to_string()),
                    _ => return wrong("`From` between types that the interpreter does not know"),
                }
            }
            ("Into", "into") => {
                let from = self.fn_named(self.world.lang.from, "from");
                let env = self.types.add_list(&[tys[1], tys[0]]);
                let value = self.arg(call, 0)?;
                self.call_fn(from, env, vec![value])?
            }
            ("ToString" | "ToOwned", _) => {
                let at = self.behind(call, 0)?;
                match at.kind {
                    WhereKind::Str(text) => Value::String(text.to_string()),
                    WhereKind::Slice(from, len) => {
                        let TyKind::Slice(of) = self.types.kind(tys[0]) else { return wrong("a slice of another type") };
                        self.clone_range(call, &at.pointer, from, len, of)?
                    }
                    _ => self.clone_at(&at, tys[0])?,
                }
            }
            ("PartialEq", _) => {
                let (a, b) = (self.behind(call, 0)?, self.behind(call, 1)?);
                let equal = self.equal(&a, tys[0], &b, tys[1])?;
                truth(equal == (name == "eq"))
            }
            ("PartialOrd", _) => {
                let (a, b) = (self.behind(call, 0)?, self.behind(call, 1)?);
                let order = self.compare(&a, &b, tys[0])?;
                truth(match name {
                    "lt" => order == Ordering::Less,
                    "le" => order != Ordering::Greater,
                    "gt" => order == Ordering::Greater,
                    _ => order != Ordering::Less,
                })
            }
            ("Ord", _) => {
                let order = self.compare(&call.at(0), &call.at(1), tys[0])?;
                self.arg(call, usize::from((name == "max") == (order != Ordering::Greater)))?
            }
            ("Neg" | "Not", _) => {
                let (value, ty) = self.number(call, 0)?;
                self.un(name == "not", value, ty)?
            }
            ("Deref" | "DerefMut", _) => {
                let at = self.behind(call, 0)?;
                match self.memory.get(&at.pointer)? {
                    Value::Vec(all) => Value::Slice(at.pointer.clone(), 0, all.len() as u32),
                    Value::String(text) => Value::Str(text.as_str().into()),
                    Value::Box(_) | Value::BoxDyn(..) => {
                        let TyKind::Adt(_, args) = self.types.kind(tys[0]) else { return wrong("a box of another type") };
                        let inner = self.types.list(args)[0];
                        self.follow(&at, inner)?.reference()
                    }
                    _ => return wrong("`Deref` of what the interpreter does not know"),
                }
            }
            ("Index" | "IndexMut", _) => {
                let at = self.behind(call, 0)?;
                self.index(call, at, tys[1])?
            }
            // Of `Option` and `Result` alone: `Continue(value)` or `Break(what is returned)`.
            ("Try", "branch") => {
                let Value::Tree(variant, parts) = self.arg(call, 0)? else { return wrong("`?` on what was moved") };
                let good = parts.len() == 1 && (variant == 1) == self.is_adt(tys[0], "Option");
                if good { Value::Tree(0, parts) } else { Value::Tree(1, vec![Value::Tree(variant, parts)]) }
            }
            ("Try", "from_output") => {
                let good = u32::from(self.is_adt(tys[0], "Option"));
                Value::Tree(good, vec![self.arg(call, 0)?])
            }
            ("FromResidual", _) => {
                let residual = self.arg(call, 0)?;
                match residual {
                    Value::Tree(1, mut parts) => {
                        let error = |this: &Self, ty: Ty| match this.types.kind(ty) {
                            TyKind::Adt(_, args) => this.types.list(args).last().copied(),
                            _ => None,
                        };
                        let (Some(to), Some(from), Some(value)) = (error(self, tys[0]), error(self, tys[1]), parts.pop()) else { return wrong("`?` on what the interpreter does not know") };
                        let env = self.types.add_list(&[to, from]);
                        Value::Tree(1, vec![self.call_fn(self.fn_named(self.world.lang.from, "from"), env, vec![value])?])
                    }
                    nothing => nothing,
                }
            }
            ("FnOnce" | "FnMut" | "Fn", _) => {
                let callee = self.arg(call, 0)?;
                match self.arg(call, 1)? {
                    Value::Tree(_, args) => self.call_value(callee, tys[0], args)?,
                    _ => return wrong("the arguments of a closure are a tuple"),
                }
            }
            ("Iterator" | "DoubleEndedIterator" | "IntoIterator" | "FromIterator", _) => self.iterators(call)?,
            ("int", _) => self.integers(call)?,
            ("Box", "new") => Value::Box(Box::new(self.arg(call, 0)?)),
            ("Vec" | "slice", _) => self.vectors(call)?,
            ("String" | "str", _) => self.strings(call)?,
            ("Option" | "Result", _) => self.options(call)?,
            ("RangeInclusive", "new") => Value::Tree(0, vec![self.arg(call, 0)?, self.arg(call, 1)?, Value::Int(0)]),
            (_, name) => match operator(name) {
                Some((op, assign)) => self.operators(call, op, assign)?,
                None => return wrong(format!("the interpreter has no `{}::{name}`", call.owner)),
            },
        })
    }

    // Parts of a call.

    fn arg(&mut self, call: &Call<'a>, n: usize) -> Res<Value> {
        Ok(std::mem::replace(self.memory.get(&call.held[n].0)?, Value::Gone))
    }
    fn int(&mut self, call: &Call<'a>, n: usize) -> Res<u64> {
        self.memory.get(&call.held[n].0)?.int()
    }
    fn text(&mut self, call: &Call<'a>, n: usize) -> Res<String> {
        let at = self.behind(call, n)?;
        self.text_at(&at)
    }
    fn text_at(&mut self, at: &Where) -> Res<String> {
        if let WhereKind::Str(text) = &at.kind { return Ok(text.to_string()) }
        match self.memory.get(&at.pointer)? {
            Value::String(text) => Ok(text.clone()),
            Value::Str(text) => Ok(text.to_string()),
            other => wrong(format!("a text is needed, not {other:?}")),
        }
    }
    /// What the reference that is argument `n` leads to.
    fn behind(&mut self, call: &Call<'a>, n: usize) -> Res<Where> {
        let (pointer, ty) = call.held[n].clone();
        let to = match self.types.kind(ty) {
            TyKind::Ref { to, .. } => to,
            _ => ty,
        };
        self.follow(&Where::thin(pointer), to)
    }
    /// A number, given itself or by reference.
    fn number(&mut self, call: &Call<'a>, n: usize) -> Res<(u64, Ty)> {
        let (pointer, ty) = call.held[n].clone();
        match self.types.kind(ty) {
            TyKind::Ref { to, .. } => {
                let at = self.follow(&Where::thin(pointer), to)?;
                Ok((self.memory.get(&at.pointer)?.int()?, to))
            }
            _ => Ok((self.memory.get(&pointer)?.int()?, ty)),
        }
    }
    fn hold(&mut self, call: &mut Call<'a>, value: Value, ty: Ty) -> Pointer {
        let pointer = self.memory.push(value);
        call.held.push((pointer.clone(), ty));
        pointer
    }
    fn vec_of(&mut self, of: Ty) -> Ty {
        let args = self.types.add_list(&[of]);
        self.types.add(TyKind::Adt(self.world.lang.vec, args))
    }
    fn new_list(&mut self, call: &mut Call<'a>, of: Ty) -> Pointer {
        let ty = self.vec_of(of);
        self.hold(call, Value::Vec(Vec::new()), ty)
    }
    fn push(&mut self, list: &Pointer, value: Value) -> Res<()> {
        self.vec_at(list)?.push(value);
        Ok(())
    }
    fn vec_at(&mut self, at: &Pointer) -> Res<&mut Vec<Value>> {
        match self.memory.get(at)? {
            Value::Vec(all) => Ok(all),
            other => wrong(format!("a vector is needed, not {other:?}")),
        }
    }
    fn take(&mut self, at: &Pointer) -> Res<Value> {
        Ok(std::mem::replace(self.memory.get(at)?, Value::Gone))
    }
    fn fn_named(&self, of: crate::world::TraitId, name: &str) -> FnId {
        let fns = &self.world.trait_(of).fns;
        *fns.iter().find(|f| self.world.text(self.world.func(**f).name) == name).expect("the library has it")
    }

    // What works for all types.

    fn show(&mut self, at: &Where, ty: Ty) -> Res<()> {
        let text = match (&at.kind, self.types.kind(ty)) {
            (WhereKind::Str(text), _) => text.to_string(),
            (_, TyKind::Int(int)) => {
                let n = self.memory.get(&at.pointer)?.int()?;
                if int.signed() { (n as i64).to_string() } else { n.to_string() }
            }
            (_, TyKind::Bool) => (self.memory.get(&at.pointer)?.int()? != 0).to_string(),
            (_, TyKind::Char) => char::from_u32(self.memory.get(&at.pointer)?.int()? as u32).unwrap_or('?').to_string(),
            (_, TyKind::Tuple(_)) => "()".into(),
            (_, TyKind::Ref { to, .. }) => {
                let inner = self.follow(at, to)?;
                return self.show(&inner, to);
            }
            (WhereKind::Slice(from, len), TyKind::Slice(of)) => return self.show_all(&at.pointer, *from, *len, of),
            (_, TyKind::Adt(adt, args)) => match self.library_name(adt) {
                Some("String") => self.text_at(at)?,
                Some("Box") => {
                    let inner = self.types.list(args)[0];
                    let to = self.follow(at, inner)?;
                    return self.show(&to, inner);
                }
                Some("Vec") => {
                    let len = self.vec_at(&at.pointer)?.len();
                    return self.show_all(&at.pointer, 0, len as u32, self.types.list(args)[0]);
                }
                Some("Option") => match self.memory.get(&at.pointer)? {
                    Value::Tree(0, _) => "None".into(),
                    _ => {
                        self.out.push_str("Some ");
                        return self.show(&Where::thin(at.pointer.child(0)), self.types.list(args)[0]);
                    }
                },
                _ => return self.show_other(at, ty),
            },
            _ => return self.show_other(at, ty),
        };
        self.out.push_str(&text);
        self.out.push(' ');
        Ok(())
    }

    fn show_all(&mut self, all: &Pointer, from: u32, len: u32, of: Ty) -> Res<()> {
        self.out.push_str("[ ");
        for i in from..from + len { self.show(&Where::thin(all.child(i)), of)? }
        self.out.push_str("] ");
        Ok(())
    }

    /// By the case's own impl.
    fn show_other(&mut self, at: &Where, ty: Ty) -> Res<()> {
        let of = self.world.symbols.find("Show").and_then(|name| self.world.name(crate::world::ScopeId(0), crate::world::Space::Types, name));
        let Some(crate::world::Def::Trait(of)) = of else { return wrong("no `Show`") };
        self.by_impl(self.fn_named(of, "show"), &[ty], vec![at.clone().reference()]).map(|_| ())
    }

    /// Calls a trait's function, but only if the case has written it.
    fn by_impl(&mut self, id: FnId, tys: &[Ty], args: Vec<Value>) -> Res<Value> {
        let env = self.types.add_list(tys);
        let is_dyn = matches!(self.types.kind(tys[0]), TyKind::Dyn(..));
        if !is_dyn && self.resolve(id, env)?.is_none() {
            return wrong(format!("the interpreter has no `{}` for {}", self.world.fn_name(id), self.show_ty(tys[0])));
        }
        self.call_fn(id, env, args)
    }

    fn clone_at(&mut self, at: &Where, ty: Ty) -> Res<Value> {
        if self.is_copy(ty) || !self.needs_drop(ty) && !matches!(self.types.kind(ty), TyKind::Adt(..)) { return Ok(self.memory.get(&at.pointer)?.clone()) }
        match self.types.kind(ty) {
            TyKind::Adt(adt, args) => {
                let args = self.types.list(args).to_vec();
                match self.library_name(adt) {
                    Some("String" | "Iter") => return Ok(self.memory.get(&at.pointer)?.clone()),
                    Some("Vec") => {
                        let len = self.vec_at(&at.pointer)?.len() as u32;
                        let mut call = Call::default();
                        return self.clone_range(&mut call, &at.pointer, 0, len, args[0]);
                    }
                    Some("Box") => {
                        let inner = self.clone_at(&Where::thin(at.pointer.child(0)), args[0])?;
                        return Ok(Value::Box(Box::new(inner)));
                    }
                    Some(_) => {}
                    None => {
                        let clone = self.world.lang.clone;
                        let derived = self.find_impl(clone, &[ty]).is_some_and(|(id, _)| self.world.impl_(id).derived);
                        if !derived { return self.by_impl(self.fn_named(clone, "clone"), &[ty], vec![at.clone().reference()]) }
                    }
                }
            }
            TyKind::Tuple(_) | TyKind::Array(..) | TyKind::Closure(_) => {}
            _ => return wrong(format!("the interpreter cannot clone {}", self.show_ty(ty))),
        }
        let Value::Tree(variant, parts) = self.memory.get(&at.pointer)? else { return wrong("a clone of what is not there") };
        let (variant, count) = (*variant, parts.len());
        let tys = self.parts(ty, variant);
        let parts = (0..count).map(|i| self.clone_at(&Where::thin(at.pointer.child(i as u32)), tys[i])).collect::<Res<_>>()?;
        Ok(Value::Tree(variant, parts))
    }

    fn clone_range(&mut self, call: &mut Call<'a>, all: &Pointer, from: u32, len: u32, of: Ty) -> Res<Value> {
        let list = self.new_list(call, of);
        for i in from..from + len {
            let one = self.clone_at(&Where::thin(all.child(i)), of)?;
            self.push(&list, one)?;
        }
        self.take(&list)
    }

    fn default(&mut self, ty: Ty) -> Res<Value> {
        Ok(match self.types.kind(ty) {
            TyKind::Int(_) | TyKind::Bool | TyKind::Char => Value::Int(0),
            TyKind::Ref { .. } => Value::Str("".into()),
            TyKind::Tuple(tys) => {
                let id = self.fn_named(self.world.lang.default, "default");
                let tys = self.types.list(tys).to_vec();
                let parts = tys.into_iter().map(|ty| self.of_type(id, ty)).collect::<Res<_>>()?;
                Value::Tree(0, parts)
            }
            TyKind::Adt(adt, args) => {
                let id = self.fn_named(self.world.lang.default, "default");
                match self.library_name(adt) {
                    Some("Vec") => Value::Vec(Vec::new()),
                    Some("String") => Value::String(String::new()),
                    Some("Option") => Value::Tree(0, Vec::new()),
                    Some("Box") => Value::Box(Box::new(self.of_type(id, self.types.list(args)[0])?)),
                    _ => {
                        let parts = self.parts(ty, 0).into_iter().map(|ty| self.of_type(id, ty)).collect::<Res<_>>()?;
                        Value::Tree(0, parts)
                    }
                }
            }
            _ => return wrong(format!("the interpreter has no `default` for {}", self.show_ty(ty))),
        })
    }

    fn of_type(&mut self, id: FnId, ty: Ty) -> Res<Value> {
        let env = self.types.add_list(&[ty]);
        self.call_fn(id, env, Vec::new())
    }

    fn equal(&mut self, a: &Where, ta: Ty, b: &Where, tb: Ty) -> Res<bool> {
        let text = |types: &crate::types::Types, world: &crate::world::World, ty: Ty| match types.kind(ty) {
            TyKind::Str => true,
            TyKind::Adt(adt, _) => adt == world.lang.string,
            _ => false,
        };
        let is_ref = |this: &Self, ty: Ty| if let TyKind::Ref { to, .. } = this.types.kind(ty) { Some(to) } else { None };
        match (is_ref(self, ta), is_ref(self, tb)) {
            (Some(to), _) => {
                let a = self.follow(a, to)?;
                return match is_ref(self, tb) {
                    Some(tb) => { let b = self.follow(b, tb)?; self.equal(&a, to, &b, tb) }
                    None => self.equal(&a, to, b, tb),
                };
            }
            (None, Some(to)) => {
                let b = self.follow(b, to)?;
                return self.equal(a, ta, &b, to);
            }
            _ => {}
        }
        if text(&self.types, self.world, ta) && text(&self.types, self.world, tb) { return Ok(self.text_at(a)? == self.text_at(b)?) }
        match (self.types.kind(ta), self.types.kind(tb)) {
            (TyKind::Int(_) | TyKind::Bool | TyKind::Char, _) => Ok(self.memory.get(&a.pointer)?.int()? == self.memory.get(&b.pointer)?.int()?),
            (TyKind::Slice(x), TyKind::Slice(y)) => {
                let (WhereKind::Slice(from, len), WhereKind::Slice(from_b, len_b)) = (&a.kind, &b.kind) else { return wrong("a slice without its length") };
                if len != len_b { return Ok(false) }
                self.equal_parts(a, *from, b, *from_b, *len, |_, _| (x, y))
            }
            (TyKind::Adt(adt, args), TyKind::Adt(_, args_b)) if self.library_name(adt) == Some("Vec") => {
                let (len, len_b) = (self.vec_at(&a.pointer)?.len(), self.vec_at(&b.pointer)?.len());
                let (x, y) = (self.types.list(args)[0], self.types.list(args_b)[0]);
                Ok(len == len_b && self.equal_parts(a, 0, b, 0, len as u32, |_, _| (x, y))?)
            }
            (TyKind::Adt(adt, args), _) if self.library_name(adt) == Some("Box") => {
                let inner = self.types.list(args)[0];
                let (a, b) = (self.follow(a, inner)?, self.follow(b, inner)?);
                self.equal(&a, inner, &b, inner)
            }
            (kind, _) => {
                if let TyKind::Adt(adt, _) = kind && self.library_name(adt).is_none() {
                    let eq = self.world.lang.eq;
                    if !self.find_impl(eq, &[ta, tb]).is_some_and(|(id, _)| self.world.impl_(id).derived) {
                        return Ok(self.by_impl(self.fn_named(eq, "eq"), &[ta, tb], vec![a.clone().reference(), b.clone().reference()])?.int()? != 0);
                    }
                }
                let (Value::Tree(va, parts), vb) = (self.memory.get(&a.pointer)?.clone(), self.memory.get(&b.pointer)?.clone()) else { return wrong("compares what is not there") };
                let Value::Tree(vb, _) = vb else { return wrong("compares what is not there") };
                if va != vb { return Ok(false) }
                let tys = self.parts(ta, va);
                self.equal_parts(a, 0, b, 0, parts.len() as u32, |i, _| (tys[i], tys[i]))
            }
        }
    }

    fn equal_parts(&mut self, a: &Where, from: u32, b: &Where, from_b: u32, len: u32, tys: impl Fn(usize, ()) -> (Ty, Ty)) -> Res<bool> {
        for i in 0..len {
            let (x, y) = tys(i as usize, ());
            if !self.equal(&Where::thin(a.pointer.child(from + i)), x, &Where::thin(b.pointer.child(from_b + i)), y)? { return Ok(false) }
        }
        Ok(true)
    }

    fn compare(&mut self, a: &Where, b: &Where, ty: Ty) -> Res<Ordering> {
        match self.types.kind(ty) {
            TyKind::Ref { to, .. } => {
                let (a, b) = (self.follow(a, to)?, self.follow(b, to)?);
                self.compare(&a, &b, to)
            }
            TyKind::Str => Ok(self.text_at(a)?.cmp(&self.text_at(b)?)),
            TyKind::Int(_) | TyKind::Bool | TyKind::Char => {
                let (x, y) = (self.memory.get(&a.pointer)?.int()?, self.memory.get(&b.pointer)?.int()?);
                let signed = matches!(self.types.kind(ty), TyKind::Int(int) if int.signed());
                Ok(if signed { (x as i64).cmp(&(y as i64)) } else { x.cmp(&y) })
            }
            TyKind::Adt(..) | TyKind::Tuple(_) => {
                let derived = self.find_impl(self.world.lang.ord, &[ty, ty]).is_none_or(|(id, _)| self.world.impl_(id).derived);
                let (Value::Tree(va, parts), Value::Tree(vb, _)) = (self.memory.get(&a.pointer)?.clone(), self.memory.get(&b.pointer)?.clone()) else { return wrong("compares what is not there") };
                if !derived { return wrong("a `PartialOrd` that is written by hand is left out") }
                if va != vb { return Ok(va.cmp(&vb)) }
                for (i, ty) in self.parts(ty, va).into_iter().enumerate().take(parts.len()) {
                    let order = self.compare(&Where::thin(a.pointer.child(i as u32)), &Where::thin(b.pointer.child(i as u32)), ty)?;
                    if order != Ordering::Equal { return Ok(order) }
                }
                Ok(Ordering::Equal)
            }
            _ => wrong(format!("the interpreter cannot compare {}", self.show_ty(ty))),
        }
    }

    fn operators(&mut self, call: &Call<'a>, op: BinOp, assign: bool) -> Res<Value> {
        if let TyKind::Adt(..) = self.types.kind(call.tys[0]) {
            let more = self.text(call, 1)?;
            if assign {
                let at = self.behind(call, 0)?;
                let Value::String(text) = self.memory.get(&at.pointer)? else { return wrong("`+=` on what is no text") };
                text.push_str(&more);
                return Ok(Value::unit());
            }
            let Value::String(mut text) = self.arg(call, 0)? else { return wrong("`+` on what is no text") };
            text.push_str(&more);
            return Ok(Value::String(text));
        }
        let ((x, ty), (y, ty_y)) = (self.number(call, 0)?, self.number(call, 1)?);
        let result = self.bin(op, x, y, ty, ty_y)?;
        if !assign { return Ok(result) }
        let at = self.behind(call, 0)?;
        *self.memory.get(&at.pointer)? = result;
        Ok(Value::unit())
    }

    fn integers(&mut self, call: &Call<'a>) -> Res<Value> {
        // The functions have no type argument that tells the type, but the first parameter or the result does.
        let ty = match call.held.first() {
            Some((_, ty)) => *ty,
            None => return wrong("the interpreter does not have it: write the number"),
        };
        let TyKind::Int(int) = self.types.kind(ty) else { return wrong("a number of another type") };
        let x = self.int(call, 0)?;
        let wide = |n: u64| if int.signed() { i128::from(n as i64) } else { i128::from(n) };
        let bits = if int.bits() == 64 { x } else { x & ((1 << int.bits()) - 1) };
        let a = wide(x);
        let small = |n: Option<u64>| n.map(Value::Int).ok_or(Halt::Panic);
        match call.name {
            "count_ones" => return Ok(Value::Int(bits.count_ones().into())),
            "leading_zeros" => return Ok(Value::Int((bits.leading_zeros() - (64 - int.bits())).into())),
            "trailing_zeros" => return Ok(Value::Int(bits.trailing_zeros().min(int.bits()).into())),
            "abs" => return small(super::fits(int, a.abs())),
            "pow" => {
                let mut result = 1i128;
                for _ in 0..self.int(call, 1)? {
                    result = result.checked_mul(a).ok_or(Halt::Panic)?;
                    super::fits(int, result).ok_or(Halt::Panic)?;
                    if matches!(result, 0 | 1) { break }
                }
                return small(super::fits(int, result));
            }
            _ => {}
        }
        let b = wide(self.int(call, 1)?);
        let Some((how, op)) = call.name.split_once('_') else { return wrong(format!("the interpreter has no `{}`", call.name)) };
        let exact = match op {
            "add" => a + b,
            "sub" => a - b,
            "mul" => a * b,
            _ => return wrong(format!("the interpreter has no `{}`", call.name)),
        };
        let fit = super::fits(int, exact);
        Ok(match how {
            "wrapping" => Value::Int(super::wrapped(int, exact as u64)),
            "checked" => fit.map_or(Value::Tree(0, Vec::new()), |n| some(Value::Int(n))),
            _ => {
                let bits = int.bits() - u32::from(int.signed());
                let limit = if exact > 0 { (1i128 << bits) - 1 } else if int.signed() { -(1i128 << bits) } else { 0 };
                Value::Int(fit.unwrap_or(limit as u64))
            }
        })
    }

    fn index(&mut self, call: &Call<'a>, at: Where, by: Ty) -> Res<Value> {
        let len = match (&at.kind, &at) {
            (WhereKind::Str(text), _) => text.len() as u64,
            (WhereKind::Slice(_, len), _) => (*len).into(),
            (_, at) => match self.memory.get(&at.pointer)? {
                Value::Vec(all) => all.len() as u64,
                Value::String(text) => text.len() as u64,
                _ => return wrong("an index into what the interpreter does not know"),
            },
        };
        let index = self.memory.get(&call.held[1].0)?.clone();
        let (from, to) = match (self.types.kind(by), &index) {
            (TyKind::Int(IntTy::Usize), Value::Int(n)) => {
                if *n >= len { return Err(Halt::Panic) }
                return Ok(Value::Ref(at.pointer.child(at.offset() + *n as u32)));
            }
            (TyKind::Adt(adt, _), Value::Tree(_, parts)) => match (self.library_name(adt), parts.as_slice()) {
                (Some("Range"), [a, b]) => (a.int()?, b.int()?),
                (Some("RangeInclusive"), [a, b, _]) => (a.int()?, b.int()?.checked_add(1).ok_or(Halt::Panic)?),
                (Some("RangeFrom"), [a]) => (a.int()?, len),
                (Some("RangeTo"), [b]) => (0, b.int()?),
                (Some("RangeFull"), _) => (0, len),
                _ => return wrong("an index of another type"),
            },
            _ => return wrong("an index of another type"),
        };
        if from > to || to > len { return Err(Halt::Panic) }
        let is_text = matches!(at.kind, WhereKind::Str(_)) || matches!(self.memory.get(&at.pointer)?, Value::String(_));
        if is_text {
            let text = self.text_at(&at)?;
            return text.get(from as usize..to as usize).map(|part| Value::Str(part.into())).ok_or(Halt::Panic);
        }
        let offset = at.offset();
        Ok(Value::Slice(at.pointer, offset + from as u32, (to - from) as u32))
    }

    fn vectors(&mut self, call: &mut Call<'a>) -> Res<Value> {
        let of = call.tys[0];
        if matches!(call.name, "new" | "with_capacity") { return Ok(Value::Vec(Vec::new())) }
        if call.name == "into_vec" {
            let Value::Box(inside) = self.arg(call, 0)? else { return wrong("`into_vec` of no box") };
            return Ok(*inside);
        }
        let at = self.behind(call, 0)?;
        let (from, len) = match at.kind {
            WhereKind::Slice(from, len) => (from as usize, len as usize),
            _ => (0, self.vec_at(&at.pointer)?.len()),
        };
        let item = |i: usize| Value::Ref(at.pointer.child((from + i) as u32));
        Ok(match call.name {
            "len" => Value::Int(len as u64),
            "is_empty" => truth(len == 0),
            "first" => (len > 0).then(|| item(0)).map_or(none(), some),
            "last" => (len > 0).then(|| item(len - 1)).map_or(none(), some),
            "iter" | "as_slice" | "as_mut_slice" => {
                let slice = Value::Slice(at.pointer, from as u32, len as u32);
                if call.name == "iter" { Value::Tree(0, vec![slice]) } else { slice }
            }
            "to_vec" => self.clone_range(call, &at.pointer, from as u32, len as u32, of)?,
            "push" => {
                let value = self.arg(call, 1)?;
                self.vec_at(&at.pointer)?.push(value);
                Value::unit()
            }
            "pop" => self.vec_at(&at.pointer)?.pop().map_or(none(), some),
            "insert" | "remove" | "swap" => {
                let i = self.int(call, 1)? as usize;
                if i > len || (call.name != "insert" && i == len) { return Err(Halt::Panic) }
                match call.name {
                    "remove" => self.vec_at(&at.pointer)?.remove(i),
                    "insert" => {
                        let value = self.arg(call, 2)?;
                        self.vec_at(&at.pointer)?.insert(i, value);
                        Value::unit()
                    }
                    _ => {
                        let j = self.int(call, 2)? as usize;
                        if j >= len { return Err(Halt::Panic) }
                        self.items(&at.pointer)?.swap(from + i, from + j);
                        Value::unit()
                    }
                }
            }
            "reverse" => {
                self.items(&at.pointer)?[from..from + len].reverse();
                Value::unit()
            }
            "clear" | "truncate" => {
                let keep = if call.name == "clear" { 0 } else { (self.int(call, 1)? as usize).min(len) };
                let rest = self.vec_at(&at.pointer)?.split_off(keep);
                let list = self.new_list(call, of);
                *self.vec_at(&list)? = rest;
                Value::unit()
            }
            "extend_from_slice" => {
                let other = self.behind(call, 1)?;
                let WhereKind::Slice(from, len) = other.kind else { return wrong("a slice without its length") };
                for i in from..from + len {
                    let one = self.clone_at(&Where::thin(other.pointer.child(i)), of)?;
                    self.push(&at.pointer, one)?;
                }
                Value::unit()
            }
            other => return wrong(format!("the interpreter has no `{other}` for vectors")),
        })
    }

    /// The elements of an array or vector, to be put in another order.
    fn items(&mut self, at: &Pointer) -> Res<&mut Vec<Value>> {
        match self.memory.get(at)? {
            Value::Vec(all) | Value::Tree(_, all) => Ok(all),
            _ => wrong("no elements"),
        }
    }

    fn strings(&mut self, call: &mut Call<'a>) -> Res<Value> {
        if matches!(call.name, "new" | "with_capacity") { return Ok(Value::String(String::new())) }
        let text = self.text(call, 0)?;
        let change = match call.name {
            "len" => return Ok(Value::Int(text.len() as u64)),
            "is_empty" => return Ok(truth(text.is_empty())),
            "as_str" => return Ok(Value::Str(text.into())),
            "push" => format!("{text}{}", char::from_u32(self.int(call, 1)? as u32).unwrap_or('?')),
            "push_str" => format!("{text}{}", self.text(call, 1)?),
            "clear" => String::new(),
            other => return wrong(format!("the interpreter has no `{other}` for texts")),
        };
        let at = self.behind(call, 0)?;
        *self.memory.get(&at.pointer)? = Value::String(change);
        Ok(Value::unit())
    }

    fn options(&mut self, call: &mut Call<'a>) -> Res<Value> {
        let tys = call.tys.clone();
        let option = call.owner == "Option";
        // By reference.
        if matches!(call.name, "is_some" | "is_none" | "is_ok" | "is_err" | "as_ref" | "as_mut" | "take" | "replace") {
            let at = self.behind(call, 0)?;
            let Value::Tree(variant, _) = self.memory.get(&at.pointer)? else { return wrong("an option that was moved") };
            let variant = *variant;
            return Ok(match call.name {
                "is_some" | "is_err" => truth(variant == 1),
                "is_none" | "is_ok" => truth(variant == 0),
                "take" => std::mem::replace(self.memory.get(&at.pointer)?, none()),
                "replace" => {
                    let new = some(self.arg(call, 1)?);
                    std::mem::replace(self.memory.get(&at.pointer)?, new)
                }
                _ if option && variant == 0 => none(),
                _ => Value::Tree(variant, vec![Value::Ref(at.pointer.child(0))]),
            });
        }
        let Value::Tree(variant, mut parts) = self.arg(call, 0)? else { return wrong("an option that was moved") };
        // The good case has the value of type tys[0]; the other one nothing, or an error of type tys[1].
        let good = if option { variant == 1 } else { variant == 0 };
        let value = parts.pop();
        let wrap = |value: Value| if option { some(value) } else { Value::Tree(0, vec![value]) };
        let one = |value: Option<Value>| value.map_or_else(|| wrong("an option without its value"), Ok);
        Ok(match (call.name, good) {
            ("unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default", true) => one(value)?,
            ("unwrap" | "expect", false) => return Err(Halt::Panic),
            ("unwrap_or", false) => {
                let other = self.arg(call, 1)?;
                if let Some(error) = value { self.hold(call, error, tys[1]); }
                other
            }
            ("unwrap_or_else", false) => self.closure(call, 1, vec![])?,
            ("unwrap_or_default", false) => self.of_type(self.fn_named(self.world.lang.default, "default"), tys[0])?,
            ("map", true) => wrap(self.closure(call, 1, vec![one(value)?])?),
            ("map_or", true) => self.closure(call, 2, vec![one(value)?])?,
            ("map_or", false) => self.arg(call, 1)?,
            ("and_then", true) => self.closure(call, 1, vec![one(value)?])?,
            ("map" | "and_then", false) => Value::Tree(variant, value.into_iter().collect()),
            ("map_err", true) => wrap(one(value)?),
            ("map_err", false) => Value::Tree(1, vec![self.closure(call, 1, vec![one(value)?])?]),
            ("ok_or" | "ok_or_else", true) => Value::Tree(0, vec![one(value)?]),
            ("ok_or", false) => Value::Tree(1, vec![self.arg(call, 1)?]),
            ("ok_or_else", false) => Value::Tree(1, vec![self.closure(call, 1, vec![])?]),
            ("or", true) => some(one(value)?),
            ("or", false) => self.arg(call, 1)?,
            ("ok", true) | ("err", false) => some(one(value)?),
            ("ok" | "err", _) => {
                let ty = tys[usize::from(call.name == "ok")];
                self.hold(call, one(value)?, ty);
                none()
            }
            ("cloned" | "copied", false) => none(),
            ("cloned" | "copied", true) => {
                let pointer = self.memory.push(one(value)?);
                let at = self.follow(&Where::thin(pointer), tys[0])?;
                some(self.clone_at(&at, tys[0])?)
            }
            (other, _) => return wrong(format!("the interpreter has no `{other}` for options")),
        })
    }

    /// Calls the closure that is argument `n`: by value if it is needed once only, which is so for options.
    fn closure(&mut self, call: &Call<'a>, n: usize, args: Vec<Value>) -> Res<Value> {
        let ty = call.held[n].1;
        let callee = self.arg(call, n)?;
        self.call_value(callee, ty, args)
    }

    // Iterators.

    fn iterators(&mut self, call: &mut Call<'a>) -> Res<Value> {
        let tys = call.tys.clone();
        if call.name == "next" || call.name == "next_back" {
            let at = self.behind(call, 0)?;
            return self.next(&at.pointer, tys[0], call.name == "next_back");
        }
        if call.name == "from_iter" {
            let source = self.arg(call, 0)?;
            let into = self.fn_named(self.world.lang.into_iterator, "into_iter");
            let env = self.types.add_list(&[tys[2]]);
            let iter = self.call_fn(into, env, vec![source])?;
            let assoc = self.world.trait_(self.world.lang.into_iterator).assocs[1];
            let Some(ty) = self.project(assoc, env) else { return wrong("no iterator") };
            let iter = self.hold(call, iter, ty);
            return self.collect(call, &iter, ty, tys[0]);
        }
        if call.name == "into_iter" {
            let value = self.arg(call, 0)?;
            return Ok(match value {
                Value::Vec(mut all) => {
                    all.reverse();
                    Value::Tree(0, vec![Value::Vec(all)])
                }
                Value::Slice(..) => Value::Tree(0, vec![value]),
                Value::Ref(pointer) if matches!(self.types.kind(tys[0]), TyKind::Ref { .. }) => {
                    let len = self.vec_at(&pointer)?.len();
                    Value::Tree(0, vec![Value::Slice(pointer, 0, len as u32)])
                }
                iterator => iterator,
            });
        }
        // The rest is what `Iterator` provides. `all` and `any` have the iterator by reference.
        let (iter, ty) = match call.name {
            "all" | "any" => (self.behind(call, 0)?.pointer, tys[0]),
            _ => (call.held[0].0.clone(), tys[0]),
        };
        match call.name {
            "map" | "filter" => {
                let parts = vec![self.arg(call, 0)?, self.arg(call, 1)?];
                return Ok(Value::Tree(0, parts));
            }
            "rev" => return Ok(Value::Tree(0, vec![self.arg(call, 0)?])),
            "enumerate" => return Ok(Value::Tree(0, vec![self.arg(call, 0)?, Value::Int(0)])),
            "collect" => return self.collect(call, &iter, ty, tys[1]),
            _ => {}
        }
        let closure = call.held.last().expect("an iterator").clone();
        let by_ref = Value::Ref(closure.0.clone());
        let mut count = 0;
        let sum = (call.name == "fold").then(|| self.arg(call, 1)).transpose()?;
        // The value so far, where a panic finds it.
        let sum = sum.map(|value| self.hold(call, value, tys[1]));
        while let Value::Tree(1, mut item) = self.next(&iter, ty, false)? {
            let item = item.pop().expect("`Some` has a value");
            count += 1;
            match call.name {
                "count" => {
                    let item_ty = self.item_ty(ty)?;
                    let item = self.memory.push(item);
                    self.drop_at(&Where::thin(item), item_ty)?;
                }
                "fold" => {
                    let sum = sum.as_ref().expect("made above");
                    let before = self.take(sum)?;
                    *self.memory.get(sum)? = self.call_value(by_ref.clone(), closure.1, vec![before, item])?;
                }
                "for_each" => drop(self.call_value(by_ref.clone(), closure.1, vec![item])?),
                "all" | "any" => {
                    let is = self.call_value(by_ref.clone(), closure.1, vec![item])?.int()? != 0;
                    if is == (call.name == "any") { return Ok(truth(is)) }
                }
                other => return wrong(format!("the interpreter has no `{other}` for iterators")),
            }
        }
        Ok(match call.name {
            "count" => Value::Int(count),
            "fold" => self.take(&sum.expect("made above"))?,
            "all" => truth(true),
            "any" => truth(false),
            _ => Value::unit(),
        })
    }

    fn item_ty(&mut self, iter: Ty) -> Res<Ty> {
        let assoc = self.world.trait_(self.world.lang.iterator).assocs[0];
        let args = self.types.add_list(&[iter]);
        self.project(assoc, args).map_or_else(|| wrong(format!("{} is no iterator", self.show_ty(iter))), Ok)
    }

    /// `next` of the iterator that is there, the case's own ones included.
    fn next(&mut self, at: &Pointer, ty: Ty, back: bool) -> Res<Value> {
        let TyKind::Adt(adt, args) = self.types.kind(ty) else { return wrong(format!("{} is no iterator", self.show_ty(ty))) };
        let args = self.types.list(args).to_vec();
        Ok(match self.library_name(adt) {
            None => {
                let id = self.fn_named(self.world.lang.iterator, "next");
                self.by_impl(id, &[ty], vec![Value::Ref(at.clone())])?
            }
            Some("Range") => {
                let (from, to) = (self.memory.get(&at.child(0))?.int()?, self.memory.get(&at.child(1))?.int()?);
                let TyKind::Int(int) = self.types.kind(args[0]) else { return wrong("a range of what are no integers") };
                if if int.signed() { from as i64 >= to as i64 } else { from >= to } { return Ok(none()) }
                if back {
                    *self.memory.get(&at.child(1))? = Value::Int(super::wrapped(int, to.wrapping_sub(1)));
                    some(Value::Int(super::wrapped(int, to.wrapping_sub(1))))
                } else {
                    *self.memory.get(&at.child(0))? = Value::Int(super::wrapped(int, from.wrapping_add(1)));
                    some(Value::Int(from))
                }
            }
            Some("RangeInclusive") => {
                let (from, to, done) = (self.memory.get(&at.child(0))?.int()?, self.memory.get(&at.child(1))?.int()?, self.memory.get(&at.child(2))?.int()?);
                let TyKind::Int(int) = self.types.kind(args[0]) else { return wrong("a range of what are no integers") };
                if done != 0 || if int.signed() { from as i64 > to as i64 } else { from > to } { return Ok(none()) }
                if from == to {
                    *self.memory.get(&at.child(2))? = Value::Int(1);
                } else {
                    *self.memory.get(&at.child(0))? = Value::Int(super::wrapped(int, from.wrapping_add(1)));
                }
                some(Value::Int(from))
            }
            Some("Iter" | "IterMut") => {
                let Value::Slice(all, from, len) = self.memory.get(&at.child(0))?.clone() else { return wrong("an iterator that was moved") };
                if len == 0 { return Ok(none()) }
                let (item, rest) = if back { (from + len - 1, from) } else { (from, from + 1) };
                *self.memory.get(&at.child(0))? = Value::Slice(all.clone(), rest, len - 1);
                some(Value::Ref(all.child(item)))
            }
            Some("IntoIter") if !back => self.vec_at(&at.child(0))?.pop().map_or(none(), some),
            Some("Map") => match self.next(&at.child(0), args[0], back)? {
                Value::Tree(1, item) => some(self.call_value(Value::Ref(at.child(1)), args[1], item)?),
                nothing => nothing,
            },
            Some("Filter") => loop {
                let Value::Tree(1, mut item) = self.next(&at.child(0), args[0], back)? else { return Ok(none()) };
                let ty = self.item_ty(args[0])?;
                let item = self.memory.push(item.pop().expect("`Some` has a value"));
                let keep = self.call_value(Value::Ref(at.child(1)), args[1], vec![Value::Ref(item.clone())]);
                if matches!(keep, Ok(Value::Int(1))) { return Ok(some(self.take(&item)?)) }
                self.drop_at(&Where::thin(item), ty)?;
                keep?;
            },
            Some("Rev") => self.next(&at.child(0), args[0], !back)?,
            Some("Enumerate") if !back => match self.next(&at.child(0), args[0], false)? {
                Value::Tree(1, mut item) => {
                    let count = self.memory.get(&at.child(1))?;
                    let n = count.int()?;
                    *count = Value::Int(n + 1);
                    item.insert(0, Value::Int(n));
                    some(Value::Tree(0, item))
                }
                nothing => nothing,
            },
            _ => return wrong(format!("the interpreter cannot go through {}", self.show_ty(ty))),
        })
    }

    fn collect(&mut self, call: &mut Call<'a>, iter: &Pointer, ty: Ty, into: Ty) -> Res<Value> {
        let TyKind::Adt(adt, args) = self.types.kind(into) else { return wrong("collects into what the interpreter does not know") };
        let args = self.types.list(args).to_vec();
        let item_ty = self.item_ty(ty)?;
        match self.library_name(adt) {
            Some("Vec") => {
                let list = self.new_list(call, args[0]);
                while let Value::Tree(1, mut item) = self.next(iter, ty, false)? { self.push(&list, item.pop().expect("a value"))? }
                self.take(&list)
            }
            Some("String") => {
                let mut text = String::new();
                while let Value::Tree(1, item) = self.next(iter, ty, false)? { text.push(char::from_u32(item[0].int()? as u32).unwrap_or('?')) }
                Ok(Value::String(text))
            }
            Some("Option") if self.is_adt(args[0], "Vec") => {
                let TyKind::Adt(_, of) = self.types.kind(item_ty) else { return wrong("collects options of something else") };
                let of = self.types.list(of)[0];
                let list = self.new_list(call, of);
                while let Value::Tree(1, mut item) = self.next(iter, ty, false)? {
                    match item.pop().expect("a value") {
                        Value::Tree(1, mut item) => self.push(&list, item.pop().expect("a value"))?,
                        _ => return Ok(none()),
                    }
                }
                Ok(some(self.take(&list)?))
            }
            None => {
                let Some(from_iter) = self.world.symbols.find("FromIterator").and_then(|name| self.world.name(crate::world::ScopeId(0), crate::world::Space::Types, name)) else { return wrong("no `FromIterator`") };
                let crate::world::Def::Trait(of) = from_iter else { return wrong("no `FromIterator`") };
                let iter = self.take(iter)?;
                self.by_impl(self.fn_named(of, "from_iter"), &[into, item_ty, ty], vec![iter])
            }
            _ => wrong(format!("the interpreter cannot collect into {}", self.show_ty(into))),
        }
    }

    fn is_adt(&self, ty: Ty, name: &str) -> bool {
        matches!(self.types.kind(ty), TyKind::Adt(adt, _) if self.library_name(adt) == Some(name))
    }
}

/// One call of a library function.
#[derive(Default)]
struct Call<'a> {
    /// The trait, or the name of the type that the impl is for.
    owner: &'a str,
    name: &'a str,
    /// Type arguments; for a function of a trait, `Self` first.
    tys: Vec<Ty>,
    /// What it holds, the arguments first.
    held: Vec<(Pointer, Ty)>,
}

impl Call<'_> {
    fn at(&self, n: usize) -> Where {
        Where::thin(self.held[n].0.clone())
    }
}

fn some(value: Value) -> Value {
    Value::Tree(1, vec![value])
}
fn none() -> Value {
    Value::Tree(0, Vec::new())
}
fn truth(is: bool) -> Value {
    Value::Int(is.into())
}

/// The operator that a function of an operator trait stands for, and whether it is the assigning one.
fn operator(name: &str) -> Option<(BinOp, bool)> {
    let (name, assign) = name.strip_suffix("_assign").map_or((name, false), |name| (name, true));
    use BinOp::*;
    let all = [("add", Add), ("sub", Sub), ("mul", Mul), ("div", Div), ("rem", Rem), ("bitand", BitAnd), ("bitor", BitOr), ("bitxor", BitXor), ("shl", Shl), ("shr", Shr)];
    all.into_iter().find(|(is, _)| *is == name).map(|(_, op)| (op, assign))
}

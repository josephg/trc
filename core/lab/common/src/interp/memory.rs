//! Values and where they are.

use super::{Res, wrong};
use crate::types::{Ty, Tys};
use crate::world::FnId;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Value {
    /// Moved away, or never set.
    Gone,
    /// Integers with their sign extended, `bool`, `char`.
    Int(u64),
    /// Tuple, array, struct, enum or closure: variant and parts.
    Tree(u32, Vec<Value>),
    Box(Box<Value>),
    BoxDyn(Box<Value>, Ty),
    /// A `Vec`, or what a `Box<[T]>` has in it. The library's iterator by value has the rest in reverse order.
    Vec(Vec<Value>),
    String(String),
    Ref(Pointer),
    /// First element and length.
    Slice(Pointer, u32, u32),
    Dyn(Pointer, Ty),
    /// `&str`. The text cannot change while it is borrowed, so a copy will do.
    Str(Rc<str>),
    Fn(FnId, Tys),
    /// A closure without captures, as a function pointer.
    ClosureFn(Ty),
}

impl Value {
    pub fn int(&self) -> Res<u64> {
        match self {
            Value::Int(n) => Ok(*n),
            other => wrong(format!("a number is needed, not {other:?}")),
        }
    }
    pub fn count(&self) -> usize {
        match self {
            Value::Tree(_, all) | Value::Vec(all) => all.len(),
            Value::Box(_) | Value::BoxDyn(..) => 1,
            _ => 0,
        }
    }
    pub fn unit() -> Value {
        Value::Tree(0, Vec::new())
    }
}

/// A cell and the way to a part of the value in it.
#[derive(Clone, Debug)]
pub struct Pointer {
    cell: u32,
    /// Cells are used again; this tells whether it is still the same one.
    serial: u32,
    way: Vec<u32>,
}

impl Pointer {
    pub fn child(&self, step: u32) -> Pointer {
        let mut way = Vec::with_capacity(self.way.len() + 1);
        way.extend(&self.way);
        way.push(step);
        Pointer { way, ..*self }
    }
    pub fn within(&self, other: &Pointer) -> bool {
        (self.cell, self.serial) == (other.cell, other.serial) && self.way.starts_with(&other.way)
    }
}

/// A place while it is worked with.
#[derive(Clone, Debug)]
pub struct Where {
    pub pointer: Pointer,
    pub kind: WhereKind,
}

#[derive(Clone, Debug)]
pub enum WhereKind {
    Thin,
    /// These elements of the array, vector or boxed slice that `pointer` leads to.
    Slice(u32, u32),
    /// The type that the value has.
    Dyn(Ty),
    Str(Rc<str>),
}

impl Where {
    pub fn thin(pointer: Pointer) -> Where {
        Where { pointer, kind: WhereKind::Thin }
    }
    pub fn offset(&self) -> u32 {
        if let WhereKind::Slice(from, _) = self.kind { from } else { 0 }
    }
    pub fn reference(self) -> Value {
        match self.kind {
            WhereKind::Thin => Value::Ref(self.pointer),
            WhereKind::Slice(from, len) => Value::Slice(self.pointer, from, len),
            WhereKind::Dyn(ty) => Value::Dyn(self.pointer, ty),
            WhereKind::Str(text) => Value::Str(text),
        }
    }
}

const STATIC: u32 = 1 << 31;

#[derive(Default)]
pub struct Memory {
    cells: Vec<(u32, Value)>,
    statics: Vec<Value>,
    serial: u32,
}

impl Memory {
    pub fn len(&self) -> u32 {
        self.cells.len() as u32
    }
    pub fn push(&mut self, value: Value) -> Pointer {
        self.serial += 1;
        self.cells.push((self.serial, value));
        self.pointer(self.len() - 1)
    }
    pub fn push_static(&mut self, value: Value) -> Pointer {
        self.statics.push(value);
        Pointer { cell: STATIC | (self.statics.len() as u32 - 1), serial: 0, way: Vec::new() }
    }
    pub fn pointer(&self, cell: u32) -> Pointer {
        Pointer { cell, serial: self.cells[cell as usize].0, way: Vec::new() }
    }
    pub fn truncate(&mut self, len: u32) {
        self.cells.truncate(len as usize);
    }
    pub fn get(&mut self, pointer: &Pointer) -> Res<&mut Value> {
        let mut value = if pointer.cell & STATIC != 0 {
            &mut self.statics[(pointer.cell & !STATIC) as usize]
        } else {
            match self.cells.get_mut(pointer.cell as usize) {
                Some((serial, value)) if *serial == pointer.serial => value,
                _ => return wrong("a reference to a local of a function that is over"),
            }
        };
        for step in &pointer.way {
            value = match value {
                Value::Tree(_, all) | Value::Vec(all) => match all.get_mut(*step as usize) {
                    Some(part) => part,
                    None => return wrong("a reference to a part that is not there"),
                },
                Value::Box(inside) | Value::BoxDyn(inside, _) => inside,
                Value::Gone => return wrong("a use of a part of what was moved or never set"),
                other => return wrong(format!("a part of {other:?}")),
            };
        }
        Ok(value)
    }
}

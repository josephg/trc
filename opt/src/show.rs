//! A body as text, for people.
use crate::func::*;
use std::fmt::{Display, Formatter, Result};

struct List<'a>(&'a [Value]);
impl Display for List<'_> {
    fn fmt(&self, f: &mut Formatter) -> Result {
        for (i, v) in self.0.iter().enumerate() {
            write!(f, "{}{v:?}", if i == 0 { "" } else { ", " })?;
        }
        Ok(())
    }
}
struct To<'a>(&'a Edge);
impl Display for To<'_> {
    fn fmt(&self, f: &mut Formatter) -> Result {
        write!(f, "{:?}({})", self.0.to, List(&self.0.arguments))
    }
}
struct At(Place);
impl Display for At {
    fn fmt(&self, f: &mut Formatter) -> Result {
        write!(f, "[{:?} + {}]", self.0.base, self.0.offset)
    }
}
impl Display for Func {
    fn fmt(&self, f: &mut Formatter) -> Result {
        for (s, d) in self.slots.iter() {
            writeln!(f, "  {s:?}: {} bytes, aligned to {}", d.bytes, d.align)?;
        }
        for (v, d) in self.values.iter() {
            if let Def::Pure(p) = d.def {
                writeln!(f, "  {v:?}: {:?} = {p:?}", d.ty)?;
            }
        }
        for (b, d) in self.blocks.iter() {
            writeln!(f, "{b:?}({}):", List(&d.parameters))?;
            for s in &d.steps {
                write!(f, "  ")?;
                if !s.results.is_empty() {
                    write!(f, "{} = ", List(&s.results))?;
                }
                match &s.effect {
                    Effect::Load(t, p) => writeln!(f, "load {t:?} {}", At(*p))?,
                    Effect::Store(p, v) => writeln!(f, "store {} = {v:?}", At(*p))?,
                    Effect::Copy { to, from, bytes } => writeln!(f, "copy {} = {}, {bytes} bytes", At(*to), At(*from))?,
                    Effect::Divide(o, a, b) => writeln!(f, "{o:?} {a:?}, {b:?}")?,
                    Effect::Atomic(t, p, o) => writeln!(f, "atomic {t:?} {}: {o:?}", At(*p))?,
                    Effect::Hide(v) => writeln!(f, "hide [{v:?}]")?,
                    Effect::Call { callee, arguments, room, note, .. } => {
                        writeln!(f, "call {callee:?}({}) {room:?} {note:?}", List(arguments))?
                    }
                }
            }
            match &d.end {
                End::Jump(e) => writeln!(f, "  jump {}", To(e))?,
                End::Branch(v, a, b) => writeln!(f, "  if {v:?} {} else {}", To(a), To(b))?,
                End::Switch(v, l, rest) => {
                    write!(f, "  switch {v:?}")?;
                    for (n, e) in l.iter().enumerate() {
                        write!(f, " {n}: {}", To(e))?;
                    }
                    writeln!(f, " else {}", To(rest))?
                }
                End::Return(l) => writeln!(f, "  return {}", List(l))?,
                End::Trap(t) => writeln!(f, "  {t:?}")?,
                End::Unreachable => writeln!(f, "  unreachable")?,
            }
        }
        Ok(())
    }
}

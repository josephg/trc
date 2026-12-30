//! Fns that have no body for constants: allocations, what `TypeId`s and vtables tell, and routines that core only
//! declares.
use super::{memory::Allocated, value::Leads, *};

impl Machine<'_> {
    /// An intrinsic that is only for constants, by its name; `None` if it is another one.
    #[cold]
    pub fn call_builtin(&mut self, f: FnId, args: &[Value]) -> Option<Value> {
        let g = self.g;
        let name = g.name(g.fns[f].name);
        match name {
            "const_allocate" => Some(self.allocate(args[0].bits(), args[1].bits())),
            "const_deallocate" => Some(self.free(args[0], args[1].bits(), args[2].bits())),
            "const_make_global" => Some(self.make_global(args[0])),
            _ => name.strip_prefix("type_").and_then(|what| self.about_type(what, args)),
        }
    }
    fn allocate(&mut self, size: i64, align: i64) -> Value {
        let align = least_align(align);
        if align < 1 || align & (align - 1) != 0 || align >> 30 != 0 {
            self.bad("invalid alignment passed to `const_allocate`");
        }
        if size as u64 >> 30 != 0 {
            self.bad("a constant needs too much memory");
        }
        let mut block = Block::new(size as usize, align as u32);
        block.allocated = Allocated::Yes;
        self.memory.push(block);
        self.allocations += 1;
        Value::start_of(Target::own(self.memory.len() - 1))
    }
    /// The allocation that `p` leads into, and whether it was made global.
    fn allocation(&mut self, p: Value) -> Option<(&mut Block, bool)> {
        let p = p.as_pointer()?;
        let Leads::Own(i) = p.to.get() else { return None };
        let m = self.memory.get_mut(i)?;
        match m.allocated {
            Allocated::Yes if p.at == 0 => Some((m, false)),
            Allocated::Global => Some((m, true)),
            _ => None,
        }
    }
    fn is_none(&self, name: &str) -> ! {
        self.bad(format!("the pointer passed to `{name}` does not point to a heap allocation"))
    }
    fn make_global(&mut self, p: Value) -> Value {
        let Some((m, false)) = self.allocation(p) else {
            self.is_none("const_make_global")
        };
        m.allocated = Allocated::Global;
        p
    }
    fn free(&mut self, p: Value, size: i64, align: i64) -> Value {
        // A constant may free what is not its own: that does nothing.
        if p.as_pointer().is_some_and(|p| p.to.is_object()) {
            return p;
        }
        match self.allocation(p) {
            None => self.is_none("const_deallocate"),
            Some((_, true)) => self.bad("a global allocation is deallocated in a constant"),
            Some((m, _)) if m.bytes.len() as i64 == size && m.align as i64 == least_align(align) => {
                *m = Block::gone();
            }
            Some(_) => self.bad("an allocation is freed with another size or alignment in a constant"),
        }
        self.allocations -= 1;
        p
    }
    /// `intrinsics::type_*`, of the types whose names the first arguments point to.
    fn about_type(&mut self, what: &str, args: &[Value]) -> Option<Value> {
        use crate::reflect::{Fact, Name, Part};
        let g = self.g;
        let ty = |i: usize| {
            let named = args[i].as_pointer().filter(|p| p.at == 0).and_then(|p| match p.to.get() {
                Leads::Object(o) => g.type_named(o),
                Leads::Own(_) => None,
            });
            named.unwrap_or_else(|| self.bad("this `TypeId` does not name a type"))
        };
        if what == "vtable" {
            return Some(g.vtable_if(ty(0), ty(1)).map_or(Value::default(), Value::object));
        }
        if !matches!(what, "about" | "part" | "text" | "text_len") {
            return None;
        }
        let [which, i, j] = [1, 2, 3].map(|n| args[n].bits() as usize);
        let known = "lib/intrins.rs asks by the numbers in reflect.rs";
        let answer = match what {
            "about" => g
                .fact_of(Fact::at(which).expect(known), ty(0), i)
                .map(|fact| Value::number(fact.unwrap_or(-1))),
            "part" => g
                .part_of(Part::at(which).expect(known), ty(0), i, j)
                .map(|part| part.map_or(Value::default(), |part| Value::object(g.name_obj(part).0))),
            _ => g.name_of(Name::at(which).expect(known), ty(0), i).map(|name| {
                if what == "text_len" {
                    Value::number(name.len() as i64)
                } else {
                    Value::object(g.text_obj(name))
                }
            }),
        };
        Some(answer.unwrap_or_else(|error| self.bad(error.to_string())))
    }
    /// A routine for `f16` and `f128` that core only declares, see soft.rs.
    #[cold]
    pub fn call_soft(&mut self, f: FnId, args: &[Value]) -> Option<u128> {
        let g = self.g;
        let x = &g.fns[f];
        if !g.in_core(x.module) {
            return None;
        }
        let arg = |(v, ty): (&Value, &Ty)| {
            if wide::is_wide(*ty) {
                self.load_wide(*v)
            } else {
                v.bits() as u64 as u128 & (u128::MAX >> (128 - 8 * g.layout(*ty).size))
            }
        };
        let args: Vec<u128> = args.iter().zip(g.list(x.params)).map(arg).collect();
        crate::fx::soft::native(g.link_name(x), &args)
    }
}
/// rustc 1.100 takes 0 as 1.
fn least_align(align: i64) -> i64 {
    if align == 0 {
        1
    } else {
        align
    }
}

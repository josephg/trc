//! `asm!` in a body: `builtin # asm(..)`, which the macro of the library makes. The operands are read, get registers,
//! and the text becomes code at once. Values go through a block of memory: it is filled first, then there is a call of
//! the intrinsic `asm_(block, code)`, for which `Emit::simd` puts the code between loads and stores of the registers,
//! and after it the places take what came out. So for all passes in between it is a call that knows the address of the
//! block.
use super::*;
use crate::{
    asm::{Class},
    target::Arch,
};

/// A `global_asm!` with several names: the first of the fns that stand for it, which has the code, and where in that
/// the labels are.
#[derive(Clone)]
pub struct Entries {
    first: FnId,
    at: std::sync::Arc<std::collections::HashMap<String, u32>>,
}

impl Fx<'_> {
    #[cold]
    pub(super) fn asm_settle(&mut self) {
        for (t, c, q, input) in std::mem::take(&mut self.asms) {
            let ty = self.norm(t, true);
            if ty.is_local() {
                fail(q, "type annotations needed");
            }
            self.asm_known(ty, c, q, input);
        }
    }
    fn asm_known(&self, ty: Ty, c: Class, q: u32, input: bool) {
        let g = self.g;
        if ty == t::NEVER {
            return;
        }
        let mut x = ty;
        if let Tk::App(a, l) = g.kind(x) {
            if mods(x) == 0 && g.is_lang(a, La::MAYBE_UNINIT) {
                x = g.list(l)[0];
            }
        }
        let v = g.vector(x);
        let ok = if mods(x) != 0 {
            !g.is_fat(x) && (input || matches!(g.deref(x).0, CPTR | MPTR))
        } else {
            is_int(x) || matches!(x, t::F32 | t::F64) || v.is_some() || matches!(g.itself(x), Some(Tk::FnPtr(_, _)))
        };
        if !ok {
            fail(q, format!("cannot use value of type `{}` for inline assembly", g.tyname(ty)));
        }
        let z = g.layout(x).size;
        let x86 = g.target.arch == Arch::X64;
        let fits = match c {
            Class::Reg | Class::Abcd => v.is_none() && z <= g.pw && !(x86 && z == 1),
            Class::Byte => v.is_none() && z == 1,
            Class::Mask => is_int(x) && z <= 8,
            Class::Vreg | Class::Low | Class::Ymm | Class::Zmm => {
                let most = match c {
                    Class::Zmm => 64,
                    Class::Ymm => 32,
                    _ => 16,
                };
                z <= most
                    && if v.is_some() {
                        z > if x86 { 15 } else { 7 }
                    } else {
                        (if x86 { 4 } else { 1 }..16).contains(&z)
                    }
            }
            Class::Const | Class::Label => false,
            Class::Clobber => fail(q, "this register can only be used as a clobber"),
        };
        if !fits {
            fail(q, format!("type `{}` cannot be used with this register class", g.tyname(ty)));
        }
    }
}

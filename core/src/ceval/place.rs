//! Values in objects: their fields and variants, and what is in them.
use super::*;

/// A value of type `ty` at byte `at` of `ob`.
#[derive(Clone, Copy)]
pub(super) struct Place<'g> {
    pub g: &'g G,
    pub ob: &'g Obj,
    pub at: u32,
    pub ty: Ty,
}
impl<'g> Place<'g> {
    /// The value that object `o` is made for.
    pub fn whole(g: &'g G, o: u32, ty: Ty) -> Place<'g> {
        Place { g, ob: g.ob(o as usize), at: 0, ty }
    }
    /// What is behind an address without anything there: of size 0.
    pub fn nowhere(g: &'g G, ty: Ty) -> Place<'g> {
        static NOTHING: Obj = Obj {
            bytes: vec![],
            unset: vec![],
            relocs: vec![],
            align: 1,
            cst: true,
            own: None,
            var: false,
            val: true,
        };
        Place { g, ob: &NOTHING, at: 0, ty }
    }
    /// A value of type `ty`, so many bytes behind the start of this one.
    pub fn part(self, off: u32, ty: Ty) -> Place<'g> {
        Place { at: self.at + off, ty, ..self }
    }
    /// Of an array or slice of `el`.
    pub fn element(self, i: u32, el: Ty) -> Place<'g> {
        self.part(i * self.g.layout(el).size, el)
    }
    /// The `n` bytes from `off` on, up to 8.
    pub fn word(self, off: u32, n: u32) -> u64 {
        self.ob.word(self.at + off, n)
    }
    /// The number of scalar kind `kind` at `off`.
    pub fn scalar(self, off: u32, kind: u8) -> i64 {
        wrap(self.word(off, 1 << (kind & 3)) as i64, kind)
    }
    /// The address at `off`: the object, and where in it.
    pub fn address(self, off: u32) -> Option<(u32, u32)> {
        self.ob.reloc((self.at + off) as usize).map(|r| (r.1, r.2))
    }
    /// Is one of the `n` bytes from `off` on not set?
    pub fn is_unset(self, off: u32, n: u32) -> bool {
        self.ob.is_unset(self.at + off, n)
    }

    /// Which variant of an enum it is.
    pub fn variant(self) -> Option<VariantId> {
        self.g.variant_of(self.ty, |off, kind| {
            if self.address(off).is_some() {
                return None;
            }
            Some(self.scalar(off, kind))
        })
    }
    /// Its fields, of an enum those of its variant.
    pub fn fields(self) -> impl Iterator<Item = Place<'g>> {
        let has_variants = self.g.adt(self.ty).is_some_and(|a| a.is_enum() && a.nvariants > 1);
        let is = if has_variants { self.variant() } else { None };
        self.g
            .all_fields(self.ty)
            .into_iter()
            .filter(move |f| f.0.is_none() || is.is_none() || f.0 == is)
            .map(move |(_, i, ty)| self.part(self.g.field_off(self.ty, i) as u32, ty))
    }

    /// The value, if it is a number: no address is in it.
    pub fn number(self) -> Option<i64> {
        let has_address = !self.ob.relocs.is_empty();
        if has_address && is_int(self.ty) {
            fail(0, "unable to turn pointer into integer");
        }
        let kind = self.g.layout(self.ty).kind;
        (kind != 0 && !has_address).then(|| self.scalar(0, kind))
    }
    /// See `Holds`.
    pub fn holds(self) -> Holds {
        let mut found = Holds::NOTHING;
        self.seek(&mut found);
        found
    }
    fn seek(self, found: &mut Holds) {
        let Place { g, ty, .. } = self;
        let may_hold = Holds::CELL.when(g.cells(ty)).and(Holds::DROP.when(g.has_glue(ty)));
        if found.has(may_hold) {
            return;
        }
        match g.look(ty) {
            Tk::Array(el, n) => return self.seek_elements(el, n, may_hold, found),
            Tk::App(a, ..) if g.is_lang(a, La::MAYBE_UNINIT) => {
                *found = found.and(may_hold);
                return;
            }
            _ if g.is_union(ty) => {
                *found = found.and(may_hold);
                return;
            }
            Tk::App(a, ..) if g.is_lang(a, La::UNSAFE_CELL) => *found = found.and(Holds::CELL),
            _ if g.adt(ty).is_some_and(|a| a.drop.is_some()) => *found = found.and(Holds::DROP),
            _ => {}
        }
        self.fields().for_each(|field| field.seek(found));
    }
    /// What an element holds is decided by its bytes and addresses (a niche may be in one), so one like that before it,
    /// without any, is not looked at.
    fn seek_elements(self, el: Ty, n: Len, may_hold: Holds, found: &mut Holds) {
        let size = self.g.layout(el).size;
        let ob = self.ob;
        for i in 0..if size == 0 { n.or_many().min(1) } else { n.known() } {
            let at = self.at + i * size;
            let is_like_last = i != 0 && {
                let last = at - size;
                let bytes = |at: u32| &ob.bytes[at as usize..(at + size) as usize];
                let next_address = ob.relocs.get(ob.relocs.partition_point(|x| x.0 < last));
                bytes(at) == bytes(last) && next_address.is_none_or(|x| x.0 >= at + size)
            };
            if !is_like_last {
                self.element(i, el).seek(found);
                if found.has(may_hold) {
                    return;
                }
            }
        }
    }
}

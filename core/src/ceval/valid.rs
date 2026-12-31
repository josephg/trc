//! What a constant holds must be a value that its type allows, and so must all that it refers to (E0080).
use super::{place::Place, *};
use rustc_hash::FxHashSet;

pub const NO_OFFSET: &str = "`extern type` field does not have a known offset";

/// Checks the value of type `ty` in object `o`, for the constant that is written at `tk`.
pub(super) fn check(g: &G, ty: Ty, o: u32, tk: u32) {
    check_all(Place::whole(g, o, ty), tk)
}
/// The same for a scalar that is known without running anything.
#[inline]
pub(super) fn check_number(g: &G, ty: Ty, v: i64, tk: u32) {
    if !ty.is_prim() || ty == t::BOOL || ty == t::CHAR {
        let ob = Obj::constant(v.to_le_bytes().to_vec(), 8);
        check_all(Place { g, ob: &ob, at: 0, ty }, tk);
    }
}

/// What a wide pointer says of what is behind it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Meta {
    /// Nothing: its type has a size.
    None,
    Length(u64),
    /// The object with the vtable.
    Vtable(u32),
}
/// A value that is still to be looked at.
#[derive(Clone, Copy)]
struct Task<'g> {
    value: Place<'g>,
    /// It is in a `ManuallyDrop`, where a reference may be to what is gone.
    is_loose: bool,
    meta: Meta,
}
struct Checker<'g> {
    g: &'g G,
    tk: u32,
    todo: Vec<Task<'g>>,
    /// The places that references lead to, each with the type that it has for them.
    seen: FxHashSet<(u32, u32, Ty, Meta)>,
}

#[inline(never)]
fn check_all(value: Place, tk: u32) {
    let first = Task { value, is_loose: false, meta: Meta::None };
    let mut checker = Checker { g: value.g, tk, todo: vec![first], seen: FxHashSet::default() };
    while let Some(task) = checker.todo.pop() {
        if mods(task.value.ty) != 0 {
            checker.pointer(task);
        } else if task.value.ty.is_prim() {
            checker.primitive(task);
        } else {
            checker.compound(task);
        }
    }
}

impl<'g> Checker<'g> {
    fn bad(&self, ty: Ty, what: &str) -> ! {
        let name = self.g.tyname(ty);
        CompileError::new(self.tk, format!("constructing invalid value of type `{name}`: encountered {what}"))
            .with_code(80)
            .raise()
    }
    /// The first `n` bytes of `value` must be set.
    fn is_set(&self, value: Place, n: u32, expected: &str) {
        if value.is_unset(0, n) {
            self.bad(value.ty, &format!("uninitialized memory, but expected {expected}"));
        }
    }

    fn pointer(&mut self, task: Task<'g>) {
        let Task { value, is_loose, .. } = task;
        let (g, ty, word) = (self.g, value.ty, self.g.pw);
        let (kind, to) = g.deref(ty);
        let is_fat = g.is_fat(ty);
        self.is_set(value, if is_fat { 2 * word } else { word }, "a pointer");
        // Pointers need a vtable too.
        let vtable = (is_fat && g.tail(to) == DYN_TAIL).then(|| match value.address(word) {
            Some((x, 0)) if g.is_vtable(x, g.end_of(to)) => x,
            _ => self.bad(ty, "a pointer, but expected a vtable pointer"),
        });
        if is_fat && vtable.is_none() && value.address(word).is_some() {
            self.bad(ty, "a pointer, but expected a length");
        }
        if kind != REF && kind != MUTREF {
            return;
        }
        let meta = match vtable {
            Some(vtable) => Meta::Vtable(vtable),
            None if is_fat => Meta::Length(value.word(word, word)),
            None => Meta::None,
        };
        let (align, size) = self.extent(to, meta);
        if size >= 1 << (8 * word - 1) {
            self.bad(ty, "invalid reference metadata: slice is bigger than largest supported object");
        }
        let Some((x, at)) = value.address(0) else {
            match value.word(0, word) {
                0 => self.bad(ty, "a null reference"),
                v if size != 0 && !is_loose => {
                    self.bad(ty, &format!("a dangling reference ({v:#x} has no provenance)"))
                }
                v if v % align as u64 != 0 => self.bad(ty, "an unaligned reference"),
                _ if size == 0 => self.behind(Place::nowhere(g, to), meta),
                _ => {}
            }
            return;
        };
        if !is_fat && g.thin_end(to).is_some() {
            fail(self.tk, NO_OFFSET);
        }
        let target = g.ob(x as usize);
        // A static may not have its value yet, and is checked for itself.
        if let Some(own) = target.own {
            if !is_loose {
                self.into_static(ty, to, &g.consts[own], at as u128 + size, size);
            }
            return;
        }
        if is_loose {
            return;
        }
        if at as u128 + size > target.bytes.len() as u128 {
            self.bad(ty, "a dangling reference (going beyond the bounds of its allocation)");
        }
        if at % align != 0 {
            self.bad(ty, "an unaligned reference");
        }
        if size == 0 {
            self.behind(Place::nowhere(g, to), meta);
        } else if self.seen.insert((x, at, to, meta)) {
            self.behind(Place { g, ob: target, at, ty: to }, meta);
        }
    }
    /// The alignment, at least 1, and the size of what a reference with `meta` leads to.
    fn extent(&self, to: Ty, meta: Meta) -> (u32, u128) {
        let g = self.g;
        // As in `about`: a length has a meaning only for what has no size.
        let align = g.about(intr::ALIGN as u32, to) as u32;
        let (align, size) = match meta {
            Meta::Vtable(vtable) => {
                let (align, size) = object_layout(g, to, vtable);
                (align, size as u128)
            }
            Meta::Length(n) if g.no_size(to) => {
                let (each, fixed) = (g.about(intr::PER as u32, to), g.about(intr::FIXED as u32, to));
                (align, (each as u128 * n as u128 + fixed as u128).next_multiple_of(align.max(1) as u128))
            }
            _ => (align, g.layout(to).size as u128),
        };
        (align.max(1), size)
    }
    fn behind(&mut self, value: Place<'g>, meta: Meta) {
        self.todo.push(Task { value, is_loose: false, meta });
    }
    /// A reference of type `ty` to a `to` of this `size` in static `of`, which ends at byte `end` of that.
    fn into_static(&self, ty: Ty, to: Ty, of: &Konst, end: u128, size: u128) {
        let whole = of.ty.peek();
        if of.import.is_some() || whole == Ty::NONE {
            return;
        }
        if !of.is_generic() && end > self.g.layout(whole).size as u128 {
            self.bad(ty, "a dangling reference (going beyond the bounds of its allocation)");
        }
        let is_read_only = of.kind != ConstKind::StaticMut && !self.g.cells(whole);
        if size != 0 && is_read_only && self.g.cells(to) {
            self.bad(ty, "`UnsafeCell` in read-only memory");
        }
    }

    /// A number and the like, `str`, `()` or `!`.
    fn primitive(&self, task: Task) {
        let Task { value, meta, .. } = task;
        let (g, ty) = (self.g, value.ty);
        match ty {
            t::UNIT => {}
            t::STR => {
                if let Meta::Length(n) = meta {
                    if value.is_unset(0, n as u32) {
                        self.bad(ty, "uninitialized data in str");
                    }
                }
            }
            t::NEVER => self.bad(ty, "a value of the never type `!`"),
            t::BOOL => {
                self.is_set(value, 1, "a boolean");
                let v = value.word(0, 1);
                if v > 1 {
                    self.bad(ty, &format!("{v:#04x}, but expected a boolean"));
                }
            }
            t::CHAR => {
                self.is_set(value, 4, "a unicode scalar value");
                let v = value.word(0, 4);
                if char::from_u32(v as u32).is_none() {
                    let range = "in `0..=0x10FFFF` but not in `0xD800..=0xDFFF`";
                    self.bad(ty, &format!("{v:#010x}, but expected a valid unicode scalar value ({range})"));
                }
            }
            _ => {
                let n = g.layout(ty).size;
                self.is_set(value, n, "a number");
                let (relocs, at) = (&value.ob.relocs, value.at);
                let next = relocs.get(relocs.partition_point(|r| r.0 + g.pw <= at));
                if next.is_some_and(|r| r.0 < at + n) {
                    fail(self.tk, "unable to turn pointer into integer");
                }
            }
        }
    }

    fn compound(&mut self, task: Task<'g>) {
        let Task { value, is_loose, meta } = task;
        let (g, ty) = (self.g, value.ty);
        match g.look(ty) {
            Tk::Array(el, n) if !n.is_zero() => self.elements(task, el, |is_unit| if is_unit { 1 } else { n.known() }),
            Tk::Array(..) => {}
            Tk::Slice(el) => {
                if let Meta::Length(n @ 1..) = meta {
                    self.elements(task, el, |is_unit| if is_unit { 1 } else { n as u32 });
                }
            }
            // One from a library is checked there, and its type not known here.
            Tk::Dyn(..) => {
                if let Meta::Vtable(vtable) = meta {
                    if let Some(of) = g.vtable_of(vtable) {
                        self.todo.push(Task { value: value.part(0, of), is_loose, meta: Meta::None });
                    }
                }
            }
            Tk::FnPtr(..) => {
                self.is_set(value, g.pw, "a function pointer");
                if value.address(0).is_none() {
                    match value.word(0, g.pw) {
                        0 => self.bad(ty, "a null function pointer"),
                        v => self.bad(ty, &format!("{v:#x}, but expected a function pointer")),
                    }
                }
            }
            Tk::Pattern(of, from, to) => {
                let inside = Task { value: Place { ty: of, ..value }, is_loose, meta };
                if mods(of) != 0 {
                    self.pointer(inside)
                } else {
                    self.primitive(inside)
                }
                self.within(inside.value, from, to)
            }
            _ if g.is_union(ty) => {}
            Tk::App(a, ..) if g.is_lang(a, La::MAYBE_UNINIT) => {}
            _ => {
                self.tag(value);
                self.fields(task);
            }
        }
    }
    /// The number, or the address in a pointer, must be one of `from..=to`, which goes on at 0 behind the largest. Of an
    /// address in an object it is enough that it is not null.
    fn within(&self, value: Place, from: u128, to: u128) {
        let n = if mods(value.ty) != 0 { self.g.pw } else { self.g.layout(value.ty).size };
        if n > 8 || value.address(0).is_some() {
            return;
        }
        let most = u64::MAX >> (64 - 8 * n);
        let (v, from, to) = (value.word(0, n) & most, from as u64 & most, to as u64 & most);
        let is_inside = if from <= to { from <= v && v <= to } else { v >= from || v <= to };
        if !is_inside {
            let expected = match (from, to) {
                (from, to) if from > to => format!("less or equal to {to}, or greater or equal to {from}"),
                (0, to) => format!("less or equal to {to}"),
                (from, to) if to == most => format!("greater or equal to {from}"),
                (from, to) => format!("in the range {from}..={to}"),
            };
            self.bad(value.ty, &format!("{v}, but expected something {expected}"))
        }
    }
    /// So many elements of type `el` as `count` says, which is told if they have no size.
    fn elements(&mut self, task: Task<'g>, el: Ty, count: impl FnOnce(bool) -> u32) {
        let (g, value) = (self.g, task.value);
        let ob = value.ob;
        let count = count(g.layout(el).size == 0);
        // Long tables are nearly always of numbers and characters: nobody has to look at their types one by one.
        let mut limited = Vec::new();
        if ob.unset.is_empty() && ob.relocs.is_empty() && limits(value.element(0, el), &mut limited) {
            let fits = |of: &Place, i: u32| {
                let of = of.part(i * g.layout(el).size, of.ty);
                match of.ty {
                    t::BOOL => of.word(0, 1) <= 1,
                    _ => char::from_u32(of.word(0, 4) as u32).is_some(),
                }
            };
            if (0..count).all(|i| limited.iter().all(|of| fits(of, i))) {
                return;
            }
        }
        let elements = (0..count).map(|i| value.element(i, el));
        self.todo.extend(elements.map(|value| Task { value, meta: Meta::None, ..task }));
    }
    /// An enum must have a variant.
    fn tag(&self, value: Place) {
        let (g, ty) = (self.g, value.ty);
        let variants = g.adt(ty).filter(|a| a.is_enum()).map(|a| a.nvariants);
        match variants {
            None | Some(1) => return,
            Some(0) => self.bad(ty, "a value of an uninhabited type"),
            _ => {}
        }
        // The tag may be in a field, where an address says one of them as well.
        let is = g.variant_of(ty, |off, kind| {
            if value.is_unset(off, 1 << (kind & 3)) {
                self.bad(ty, "uninitialized memory, but expected a valid enum tag");
            }
            value.address(off).is_none().then(|| value.scalar(off, kind))
        });
        if is.is_none() {
            self.bad(ty, "no valid enum tag");
        }
    }
    fn fields(&mut self, task: Task<'g>) {
        let (g, value) = (self.g, task.value);
        let is_manual = matches!(g.itself(value.ty), Some(Tk::App(a, ..)) if g.is_lang(a, La::MANUALLY));
        for mut field in value.fields() {
            // The place of an object depends on its alignment.
            if let Meta::Vtable(vtable) = task.meta {
                if mods(field.ty) == 0 && g.tail(field.ty) == DYN_TAIL {
                    let align = object_layout(g, field.ty, vtable).0.min(g.packed(value.ty));
                    field.at = value.at + (field.at - value.at).next_multiple_of(align);
                }
            }
            self.todo
                .push(Task { value: field, is_loose: task.is_loose || is_manual, meta: task.meta });
        }
    }
}

/// The alignment and size of a value of type `t`, which ends in an object with this vtable. The same as
/// `Fx::dyn_layout`.
#[cold]
fn object_layout(g: &G, t: Ty, vtable: u32) -> (u32, u64) {
    if g.is_dyn(t) {
        let word = |i: u32| g.ob(vtable as usize).word(i * g.pw, g.pw);
        return (word(2) as u32, word(1));
    }
    let (i, last) = g.last_field(t);
    let (align, size) = object_layout(g, last, vtable);
    let align = align.min(g.packed(t));
    let whole = align.max(g.layout(t).align());
    let off = (g.field_off(t, i) as u64).next_multiple_of(align as u64);
    (whole, (off + size).next_multiple_of(whole as u64))
}
/// Adds the parts of `value` that not every number is allowed for: `bool` and `char`. `false` if there is more to look
/// at than that, where all bytes are set and none belongs to an address.
fn limits<'g>(value: Place<'g>, to: &mut Vec<Place<'g>>) -> bool {
    let (g, ty) = (value.g, value.ty);
    if mods(ty) != 0 || matches!(ty, t::NEVER | t::STR) {
        return false;
    }
    if ty.is_prim() {
        to.extend(matches!(ty, t::BOOL | t::CHAR).then_some(value));
        return true;
    }
    match g.itself(ty) {
        Some(Tk::Array(el, _)) => {
            let before = to.len();
            limits(value.part(0, el), to) && to.len() == before
        }
        Some(Tk::Tuple(..)) => value.fields().all(|field| limits(field, to)),
        Some(Tk::Struct(a) | Tk::App(a, ..)) if !g.adts[a].is_enum() && !g.is_union(ty) => {
            value.fields().all(|field| limits(field, to))
        }
        _ => false,
    }
}

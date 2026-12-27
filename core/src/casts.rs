//! What is said of an `as` that rustc does not allow: which types do not fit, and what to write instead.
use super::*;
use crate::fail::{Applicability, Edit, Labelled, Remark};
use crate::layouts::{DYN_TAIL, LEN_TAIL, OPEN_TAIL};
use crate::marks::Extent;

const ONLY: &str =
    "an `as` expression can only be used to convert between primitive types or to coerce to a specific trait object";
const ONLY_FIELDLESS: &str =
    "an `as` expression can be used to convert enum types to numeric types only if the enum type \
    is unit-only or field-less";

const OF_TYPE: &str = "type-specific metadata";

/// Where a cast stands in the text.
struct Place {
    start: u32,
    /// The `as`.
    word: u32,
    end: u32,
}

fn help(text: &str, way: Vec<Edit>) -> Remark {
    Remark {
        level: "help",
        text: text.into(),
        ways: vec![way],
        applicability: Applicability::MachineApplicable,
        ..Remark::default()
    }
}

/// Puts `with` before the expression.
fn before(place: &Place, with: &str) -> Edit {
    Edit { from: place.start, to: place.start, is_behind: false, with: with.into() }
}

impl Fx<'_> {
    /// The cast of the expression at `start`; of `a as b as c` that whose type ends last before the cursor.
    fn place_of_cast(&self, start: u32) -> Option<Place> {
        let place = self.cast_at(start)?;
        // The arguments of a macro are copies of what is written.
        let source = |q: u32| self.g.srcpos(q);
        let (from, last) = (source(start), source(place.end - 1));
        if start < crate::X0 || last.wrapping_sub(from) != place.end - 1 - start {
            return Some(place);
        }
        Some(Place { start: from, word: source(place.word), end: last + 1 })
    }

    fn cast_at(&self, start: u32) -> Option<Place> {
        let g = self.g;
        guard(|| {
            let mut word = g.skip_operand(start);
            if g.tok(word) != kw(s::AS) {
                return None;
            }
            loop {
                let end = g.skip_ty(word + 1);
                if g.tok(end) != kw(s::AS) || end >= self.p {
                    return Some(Place { start, word, end });
                }
                word = end;
            }
        })
        .ok()
        .flatten()
    }

    /// Where the operand of the `as` at `word` begins, in an expression that begins at `start`: `b` in `a + b as c`.
    pub(super) fn cast_operand(&self, start: u32, word: u32) -> u32 {
        let g = self.g;
        let mut at = start;
        while at < word {
            let Ok(mut end) = guard(|| g.skip_operand(at)) else {
                break;
            };
            while end < word && g.tok(end) == kw(s::AS) {
                end = g.skip_ty(end + 1);
            }
            if end == word {
                return at;
            }
            if end < word {
                at = end + 1;
            } else if g.tok(at) == k::OROR {
                // The body of a closure.
                at += 1;
            } else if g.tok(at) == k::OR {
                at = (at + 1..word).find(|q| g.tok(*q) == k::OR).map_or(word, |q| q + 1);
            } else {
                break;
            }
        }
        start
    }

    /// Where the cast begins whose type ends at `end`.
    #[cold]
    pub(super) fn start_of_cast(&self, end: u32) -> u32 {
        let g = self.g;
        let word = (1..end).rev().find(|q| g.tok(*q) == kw(s::AS));
        word.map_or(end, |q| self.cast_operand(crate::attr::expr_start(g, q, false), q))
    }

    #[cold]
    pub(super) fn wrong_cast(&self, from: Ty, to: Ty, start: u32) -> ! {
        let place = self.place_of_cast(start);
        let start = place.as_ref().map_or(start, |place| place.start);
        let e = self.error_of_cast(self.sh(from), self.sh(to), start, place.as_ref());
        match place {
            // Else it is told of the type.
            Some(place) if e.tok == start => e.marking(Extent::UpTo(place.end)).raise(),
            _ => e.raise(),
        }
    }

    fn error_of_cast(&self, from: Ty, to: Ty, start: u32, place: Option<&Place>) -> CompileError {
        let g = self.g;
        // By then a number without a type has the usual one.
        let name = |ty: Ty| self.tn(ty).replace("{integer}", "i32").replace("{float}", "f64");
        let is_literal = place.is_some_and(|p| p.word == start + 1) && matches!(g.tok(start).kind(), k::STR | k::BSTR);
        let (mut a, b) = (name(from), name(to));
        if is_literal {
            a = a.replacen('&', "&'static ", 1);
        }
        let way = |e: CompileError, text: &str, edits: &dyn Fn(&Place) -> Vec<Edit>| match place {
            Some(place) => e.remark(help(text, edits(place))),
            None => e,
        };
        let maybe = |e: CompileError, text: &str, edits: &dyn Fn(&Place) -> Vec<Edit>| match place {
            Some(place) => {
                e.remark(Remark { applicability: Applicability::MaybeIncorrect, ..help(text, edits(place)) })
            }
            None => e,
        };
        let is_open_number = matches!(self.lk_any(from), Lt::IntVar | Lt::FloatVar);
        let is_number = is_int(from) || is_float(from) || is_open_number;
        let is_reference = |ty: Ty| matches!(self.der(ty).0, REF | MUTREF);
        let is_pointer = |ty: Ty| self.der(ty).0 > MUTREF;
        let is_fn = matches!(self.lk_any(from), Lt::FnPtr(..) | Lt::FnDef(..));
        let is_cenum = |ty: Ty| mods(ty) == 0 && self.is_cenum(ty);
        let is_plain = is_number || from == t::BOOL || from == t::CHAR || is_pointer(from) || is_cenum(from);
        let invalid = || CompileError::new(start, format!("casting `{a}` as `{b}` is invalid")).with_code(606);

        // A number whose type is still open is none of the types that `G` knows.
        let adt = if from & LOCAL == 0 { g.adt(from) } else { None };
        let drops = |a: &Adt| {
            let is_impl = |i: TImplId| (g.timpls[i].tr, g.timpls[i].args) == (DROP, a.ty);
            a.is_enum() && g.all(&g.timpls).any(is_impl)
        };
        if is_int(to) && adt.is_some_and(drops) {
            let text = format!("cannot cast enum `{a}` into integer `{b}` because it implements `Drop`");
            return CompileError::new(start, text);
        }
        if is_reference(from) && (is_int(to) || is_float(to) || to == t::BOOL || to == t::CHAR) {
            let inner = self.sh(self.der(from).1);
            let is_of_number =
                is_int(inner) || is_float(inner) || matches!(self.lk_any(inner), Lt::IntVar | Lt::FloatVar);
            let is_borrow = g.tok(start) == k::AND;
            return if is_of_number && is_borrow {
                let borrow = Edit {
                    from: start,
                    to: start + 1 + (g.tok(start + 1) == kw(s::MUT)) as u32,
                    is_behind: false,
                    with: String::new(),
                };
                invalid().remark(help("remove the unneeded borrow", vec![borrow]))
            } else if is_of_number {
                way(invalid(), "dereference the expression", &|p| vec![before(p, "*")])
            } else if is_int(to) && is_cenum(inner) && !is_borrow {
                maybe(invalid(), "try dereferencing before the cast", &|p| vec![before(p, "*")])
            } else if to == t::BOOL && (inner == t::STR || matches!(self.lk_any(inner), Lt::Slice(..))) {
                let text =
                    format!("consider using the `is_empty` method on `{a}` to determine if it contains anything");
                maybe(invalid(), &text, &|p| {
                    let call = Edit { from: p.word, to: p.end, is_behind: true, with: ".is_empty()".into() };
                    vec![before(p, "!"), call]
                })
            } else if is_int(to) && !is_cenum(inner) {
                invalid().help("cast through a raw pointer first")
            } else {
                invalid()
            };
        }
        if to == t::BOOL && (is_plain || is_fn) {
            let e = CompileError::new(start, format!("cannot cast `{a}` as `bool`")).with_code(54);
            return if is_number {
                way(e, "compare with zero instead", &|p| {
                    vec![Edit { from: p.word, to: p.end, is_behind: true, with: " != 0".into() }]
                })
            } else {
                e.label("unsupported cast")
            };
        }
        if to == t::CHAR && (is_plain || is_fn) {
            let e = CompileError::new(start, format!("only `u8` can be cast as `char`, not `{a}`"))
                .with_code(604)
                .label("invalid cast");
            return if from == t::U32 {
                way(e, "consider using `char::from_u32` instead", &|p| {
                    let close = Edit { from: p.word, to: p.end, is_behind: true, with: ")".into() };
                    vec![before(p, "char::from_u32("), close]
                })
            } else if is_number {
                let text = if from == t::I8 {
                    "consider casting from `u8` instead"
                } else {
                    "consider using `char::from_u32` instead (via a `u32`)"
                };
                let whole = place.map(|p| Labelled { tok: start, extent: Extent::UpTo(p.end), label: String::new() });
                let places = whole.into_iter().collect();
                e.remark(Remark { level: "help", text: text.into(), places, ..Remark::default() })
            } else {
                e
            };
        }
        if is_float(to) && (from == t::BOOL || from == t::CHAR || is_cenum(from)) {
            return invalid().help("cast through an integer first");
        }
        let is_target = is_int(to) || is_float(to) || is_pointer(to) || matches!(self.lk_any(to), Lt::FnPtr(..));
        if let (true, Some((may_be, what))) =
            (is_int(from) || matches!(self.lk_any(from), Lt::IntVar), self.metadata_of(to))
        {
            let at = place.map_or(start, |p| p.word + 1);
            let e = CompileError::new(at, format!("cannot cast `{a}` to a pointer that {may_be} wide"))
                .with_code(606)
                .marking(Extent::Type)
                .label(format!("creating a `{b}` requires both an address and {what}"));
            let inner = self.sh(self.der(to).1);
            let is_param = inner.wrapping_sub(t::PARAM0) < t::NPARAM;
            return if is_param {
                let param = self.tn(inner);
                e.note(format!("the type parameter `{param}` is not known to be `Sized`, so this pointer may be wide"))
            } else {
                e
            };
        }
        if is_int(to) && self.metadata_of(from).is_some() {
            return invalid().help("cast through a thin pointer first");
        }
        let is_thin = is_pointer(from) && self.metadata_of(from).is_none();
        if is_thin && self.metadata_of(to).is_some() {
            return CompileError::new(start, format!("cannot cast thin pointer `{a}` to wide pointer `{b}`"))
                .with_code(607);
        }
        let of_type = |ty: Ty| self.metadata_of(ty).is_some_and(|(_, what)| what == OF_TYPE);
        if is_pointer(from) && is_pointer(to) && (of_type(from) || of_type(to)) {
            return invalid().note("the pointers may have different metadata");
        }
        if is_target && (is_plain || is_fn) || is_reference(from) && is_pointer(to) {
            return invalid();
        }

        let mut e = CompileError::new(start, format!("non-primitive cast: `{a}` as `{b}`"));
        if let (true, Some(place)) = (matches!(g.tok(start), k::AND | k::ANDAND), place) {
            let mut text = String::new();
            g.write_text(start, place.word, &mut text);
            e = e.note(format!("casting reference expression `{text}` because `&` binds tighter than `as`"));
        }
        let (to_kind, to_inner) = self.der(to);
        if to_kind != 0 && !is_reference(from) && self.sh(to_inner) == from {
            let sign = if matches!(to_kind, MUTREF) || b.starts_with("*mut") {
                "&mut "
            } else {
                "&"
            };
            return way(e.label("invalid cast"), "consider borrowing the value", &|p| vec![before(p, sign)]);
        }
        let is_enum = adt.is_some_and(|a| a.is_enum());
        if is_enum && (is_int(to) || is_float(to)) {
            return e
                .label(ONLY_FIELDLESS)
                .note("see https://doc.rust-lang.org/reference/items/enumerations.html#casting for more information");
        }
        let e = e.label(ONLY);
        if self.has_from(from, to) {
            let open = format!("{}::from(", b.replacen('<', "::<", 1));
            return maybe(e, "consider using the `From` trait instead", &|p| {
                let close = Edit { from: p.word, to: p.end, is_behind: true, with: ")".into() };
                vec![before(p, &open), close]
            });
        }
        e
    }

    /// What the raw pointer `ptr` has besides its address, and whether it "is" so or "may be". None if it is thin.
    fn metadata_of(&self, ptr: Ty) -> Option<(&'static str, &'static str)> {
        let (kind, inner) = self.der(ptr);
        if kind <= MUTREF {
            return None;
        }
        let mut end = self.sh(inner);
        while end & LOCAL == 0 && mods(end) == 0 && end >= t::NPRIM && self.g.tail(end) == OPEN_TAIL {
            end = self.g.tail_type(end);
        }
        let has_tail = |tail: u8| end & LOCAL == 0 && mods(end) == 0 && end >= t::STR && self.g.tail(end) == tail;
        if !self.opaque_sized(end) {
            Some(("may be", OF_TYPE))
        } else if self.dynamic(end) || has_tail(DYN_TAIL) {
            Some(("is", "a vtable"))
        } else if end == t::STR || matches!(self.lk_any(end), Lt::Slice(_)) || has_tail(LEN_TAIL) {
            Some(("is", "a length"))
        } else if self.may_open(end) {
            Some(("may be", OF_TYPE))
        } else {
            None
        }
    }

    /// Is there an `impl From<from> for to`?
    fn has_from(&self, from: Ty, to: Ty) -> bool {
        let is_text = |ty: Ty| is_reference_to(self, ty, t::STR);
        let is_string = self
            .g
            .adt(to)
            .is_some_and(|a| self.g.name(a.name) == "String" && self.g.in_lib(a.module));
        is_string && (is_text(from) || from == t::CHAR)
    }
}

fn is_reference_to(fx: &Fx, ty: Ty, what: Ty) -> bool {
    let (kind, inner) = fx.der(ty);
    matches!(kind, REF | MUTREF) && fx.sh(inner) == what
}

//! `transmute` in a body whose parameters are not known: what is sure of the sizes, as rustc's `SizeSkeleton` has it.
use super::*;

/// What is known of the size of a type: all of it, or that it is a pointer that is as long as one to `tail`.
#[derive(Clone, Copy)]
pub(super) enum Skel {
    Known { size: u64, align: u32 },
    Pointer { never_null: bool, tail: Ty },
}
use Skel::*;
/// Why nothing is known: the parameters decide it, or this compiler does not know, which is no error.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum No {
    Generic,
    Unsure,
}

/// How deep a type may go: as `recursion_limit`.
const DEEP: u32 = 128;

impl Fx<'_> {
    /// Can `transmute` between these two be right?
    pub(super) fn same_skel(&mut self, a: Ty, b: Ty) -> bool {
        // One that changes lifetimes alone is right, whatever the type is.
        if a == b {
            return true;
        }
        match (self.skel(a, 0), self.skel(b, 0)) {
            (Err(No::Unsure), _) | (_, Err(No::Unsure)) => true,
            (Ok(Known { size: x, .. }), Ok(Known { size: y, .. })) => x == y,
            (Ok(Pointer { tail: x, .. }), Ok(Pointer { tail: y, .. })) => x == y,
            _ => false,
        }
    }
    fn skel(&mut self, t: Ty, deep: u32) -> Result<Skel, No> {
        let g = self.g;
        if deep >= DEEP {
            return Err(No::Generic);
        }
        let t = self.nz(t);
        let t = self.norm(t, true);
        if t.is_local() {
            return Err(No::Unsure);
        }
        if mods(t) != 0 {
            let to = g.deref(t).1;
            return self.pointer_skel(to, self.der(t).0 <= MUTREF);
        }
        if self.conc(t) && !g.hasj(t) {
            return if g.no_size(t) {
                Err(No::Generic)
            } else {
                Ok(of_layout(g, t))
            };
        }
        let args: &[Ty] = match g.tys[t] {
            Tk::Param(_) | Tk::Slice(_) | Tk::Dyn(..) => return Err(No::Generic),
            Tk::Proj(it, _) => return Err(if g.opaque(it) { No::Unsure } else { No::Generic }),
            Tk::FnPtr(_, _) => return Ok(Known { size: g.pw as u64, align: g.pw }),
            Tk::FnDef(..) => return Ok(Known { size: 0, align: 1 }),
            Tk::Array(e, n) => return self.array_skel(e, n, deep),
            Tk::App(_, a) => g.list(a),
            Tk::Tuple(..) => &[],
            // What it holds is written down when this body is.
            Tk::Closure(..) => return Err(No::Unsure),
            _ => return Err(No::Unsure),
        };
        let lang = |l: La| self.adt_of(t).is_some_and(|a| g.is_lang(a, l) && a.row() != 0);
        if lang(La::PHANTOM) {
            return Ok(Known { size: 0, align: 1 });
        }
        if lang(La::NON_NULL) {
            return self.pointer_skel(args[0], true);
        }
        if lang(La::PATTERN) {
            return self.skel(args[0], deep + 1);
        }
        if g.is_box(t) {
            if args.len() > 1 && !matches!(self.skel(args[1], deep + 1)?, Known { size: 0, align: 1 }) {
                return Err(No::Unsure);
            }
            return self.pointer_skel(args[0], true);
        }
        self.fields_skel(t, deep)
    }
    /// A pointer to a `to`.
    fn pointer_skel(&mut self, to: Ty, never_null: bool) -> Result<Skel, No> {
        let g = self.g;
        let to = self.nz(to);
        let to = self.norm(to, true);
        if to.is_local() {
            return Err(No::Unsure);
        }
        let known = |n: u32| Ok(Known { size: (n * g.pw) as u64, align: g.pw });
        if self.unsized_(to) {
            return known(2);
        }
        if !self.sizeless(to) {
            return known(1);
        }
        let tail = self.end_ty(to);
        // A bound may say what the metadata are.
        if let Some(pointee) = g.lang_trait(La::POINTEE).filter(|_| !tail.is_local()) {
            let metadata = self.intern(Tk::Proj(g.traits[pointee].t0, tail));
            let metadata = self.nz(metadata);
            match self.norm(metadata, true) {
                t::UNIT => return known(1),
                t::USIZE => return known(2),
                _ => {}
            }
        }
        Ok(Pointer { never_null, tail })
    }
    fn array_skel(&mut self, e: Ty, n: Len, deep: u32) -> Result<Skel, No> {
        let g = self.g;
        let generic = if g.feature("transmute_generic_consts") {
            No::Unsure
        } else {
            No::Generic
        };
        if let Some(n) = n.ty() {
            return Err(if matches!(g.itself(n), Some(Tk::Param(_))) {
                generic
            } else {
                No::Unsure
            });
        }
        match self.skel(e, deep + 1) {
            Ok(Known { size, align }) => Ok(Known { size: size * n.known() as u64, align }),
            Ok(Pointer { .. }) => Err(generic),
            Err(No::Generic) => Err(generic),
            e => e,
        }
    }
    /// A tuple, struct, enum or union that names parameters: with none by value it has a layout, and around one pointer
    /// it is like that.
    fn fields_skel(&mut self, t: Ty, deep: u32) -> Result<Skel, No> {
        let g = self.g;
        let adt = g.adt(t).copied();
        let (mut all_known, mut unsure) = (true, false);
        // Per variant: how many fields take part, and the pointer among them.
        let mut variants: Vec<(Option<VariantId>, u32, Option<(bool, Ty)>)> = vec![];
        if let Some(a) = adt.filter(|a| a.is_enum()) {
            variants.extend(a.variants.run(a.nvariants).map(|v| (Some(v), 0, None)));
        } else {
            variants.push((None, 0, None));
        }
        for (v, _, ft) in g.all_fields(t) {
            let one = variants.iter_mut().find(|x| x.0 == v).unwrap();
            match self.skel(ft, deep + 1) {
                Ok(Known { size: 0, align: 1 }) => {}
                Ok(Known { .. }) => one.1 += 1,
                Ok(Pointer { never_null, tail }) => {
                    all_known = false;
                    one.1 += 1;
                    one.2 = Some((never_null, tail));
                }
                Err(No::Unsure) => unsure = true,
                // Nothing more can make it known.
                Err(No::Generic) => return Err(No::Generic),
            }
        }
        if unsure {
            return Err(No::Unsure);
        }
        if all_known {
            if matches!(variants[..], [(_, 0, _)]) && adt.is_none_or(|a| a.repr & crate::attr::ALIGNED == 0) {
                return Ok(Known { size: 0, align: 1 });
            }
            if g.hasj(t) {
                return Err(No::Unsure);
            }
            let probe = g.subst(t, &vec![t::UNIT; t::params() as usize]);
            return crate::glob::guard(|| of_layout(g, probe)).map_err(|_| No::Unsure);
        }
        let Some(a) = adt else { return Err(No::Generic) };
        let refused = crate::attr::ALIGNED
            | crate::attr::PACKED
            | crate::attr::UNION
            | if a.is_enum() { crate::attr::C } else { 0 };
        if a.repr & refused != 0 || a.is_enum() && a.int_type().is_some() {
            return Err(No::Generic);
        }
        match variants[..] {
            [(_, 1, Some((never_null, tail)))] => Ok(Pointer { never_null, tail }),
            [(_, 1, Some((true, tail))), (_, 0, _)] | [(_, 0, _), (_, 1, Some((true, tail)))] => {
                Ok(Pointer { never_null: false, tail })
            }
            _ => Err(No::Generic),
        }
    }
}
fn of_layout(g: &G, t: Ty) -> Skel {
    let l = g.layout(t);
    Known { size: l.size as u64, align: 1 << l.lg }
}

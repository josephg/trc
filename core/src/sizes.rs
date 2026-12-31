//! Where a type must have a size, and has none or may have none: in the heads and signatures of items.
use super::*;






/// Is `S<.., name, ..>` of struct `adt` at `q`?
#[cold]
pub fn is_application(g: &G, q: u32, adt: AdtId, name: &str) -> bool {
    let is_name = g.tok(q).kind() == k::IDENT && g.tok(q).payload() == g.adts[adt].name;
    if !is_name || g.tok(q + 1) != k::LT {
        return false;
    }
    let end = g.skip_angles(q + 1) - 1;
    let is_arg = |p: &u32| (*p + 1 == end || g.tok(*p + 1) == k::COMMA) && g.tok_text(g.tok(*p)) == name;
    crate::spans::list(g, q + 2, end).iter().any(is_arg)
}

/// Of which struct in `ty` is `Self` an argument that needs a size?
#[cold]
pub fn needs_self(g: &G, ty: Ty) -> Option<AdtId> {
    match g.kind(ty) {
        Tk::App(adt, first) => {
            let args = g.list(first);
            let is_own = |(i, arg): (usize, &Ty)| *arg == t::PARAM0 && !relaxed(g, adt, i as u32);
            if args.iter().enumerate().any(is_own) {
                return Some(adt);
            }
            args.iter().find_map(|arg| needs_self(g, *arg))
        }
        Tk::Dyn(_, args, _) | Tk::FnPtr(args) => g.tuple_of(args).iter().find_map(|arg| needs_self(g, *arg)),
        Tk::Tuple(..) => g.tuple_of(self.base(ty)).iter().find_map(|arg| needs_self(g, *arg)),
        Tk::Array(inner, _) | Tk::Slice(inner) | Tk::Ptr(inner) => needs_self(g, inner),
        _ => None,
    }
}


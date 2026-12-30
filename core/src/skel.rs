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
}
fn of_layout(g: &G, t: Ty) -> Skel {
    let l = g.layout(t);
    Known { size: l.size as u64, align: 1 << l.lg }
}

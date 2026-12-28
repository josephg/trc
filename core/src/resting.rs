//! What `Fx` still knows of the body before when it begins the next one.
//!
//! One `Fx` reads thousands of bodies, and which ones depends on how the threads share them. A field that keeps
//! something of a body changes what the next one is taken for, in one compilation of a hundred: `elem1` once did, and
//! arrays lost their first element. So with `DERUST_STRICT`, as in all tests, `Fx::reset` ends with a look at its own
//! work. Each field has to be named here, else this does not compile: who adds one has to say which kind it is.
use super::*;

/// The fields of `$fx` by kind: those that must have a value again, those that must be empty, and those of which only
/// the names are given.
macro_rules! left_over {
    ($fx:ident; rest { $($rest:ident: $value:expr),* $(,)? } empty { $($empty:ident)* } other { $($other:ident)* }) => {{
        // Nor may there be more that borrows.
        let Fx { g: _, readers: _, x: _, room } = $fx;
        let Room { $($rest,)* $($empty,)* $($other: _,)* } = room;
        $(if *$rest != $value {
            return Some(stringify!($rest));
        })*
        $(if !$empty.is_empty() {
            return Some(stringify!($empty));
        })*
        None
    }};
}

/// Nothing in it, as a list has.
trait Empty {
    fn is_empty(&self) -> bool;
}
impl<T> Empty for std::cell::RefCell<Option<T>> {
    fn is_empty(&self) -> bool {
        self.borrow().is_none()
    }
}

impl Fx<'_> {
    /// Stops the compiler if something is left of the body before.
    #[cold]
    #[inline(never)]
    pub(super) fn at_rest(&self) {
        if let Some(field) = self.left_over() {
            panic!("`Fx::{field}` still knows something of the body before: see core/src/resting.rs");
        }
    }

    /// A field that `reset` should have reset, but did not.
    fn left_over(&self) -> Option<&'static str> {
        left_over!(self;
            rest { one_way: None,
                ub: self.g.ub, head_rlx: 0, asker: None, st: 0, opat: Written::NOWHERE, tail: 0, branch: (0, 0),
                    own_adt: None,
                    cut: (0, NOREF),
                marking: false, bound_at: 0, block_start: 0, last_call: 0, last_side: 0, dead: false, div: false,
                nostruct: false, need_safe: false, mwant: Ty::NONE, counted: (0, 0), hinted: 0, guess: false,
                alt_lo: usize::MAX, choosing: false, chosen: 0, ln: 0, cmode: false, kclo: false, kctx: false,
                astuple: false, gone: 0, elem1: 0, none: false, listed: 0, gat: 0, kpath: (0, 0), inner: false,
                uns: false, anylf: false, smut: 0, ltat: 0, uasg: 0, fmt: 0, fmtm: 0, rawp: NONE, tagc: NOTAG,
                bind_base: 0, arm: false, rewide: false, neg: NONE, incl: false, vbase: 0, pfi: 0, cmut: false,
                cold: NONE, trying: false, noting: 0, argof: Def::NONE, impls: 0, argat: 0, eqp: NONE, half: false,
                    pty: Ty::NONE,
                gret: NOREF, binat: 0, cur: None, polls: false, inbody: false, holes: false, trown: None,
                kb: (0, 0), pl: 0, granting: false, supq: 0, scand: 0, dfl: (0, 0), coh: false, bad: t::UNIT, projd: 0,
                projt: 0, derefs: (0, 0), waits: 0, hiding: false, hides: false, alw: None, opqs: false, bhd: 0,
                implying: false, nest: 0, said: false, never: NONE, ghost: false, gener: false, used: false,
                stop: 0, behind: 0, whole: false, unsure: false, prom: false, repeats: false, over: false,
                    is_coro: false,
                lend_ok: false, mutp: 0, lent_star: 0, half_or: 0, halfo: false, plain: false,
            }
            empty {
                cheads kept ltl vars undo loopstack cx args hints opens asms again choice ends lents named temps reps anys
                numeq raws good lent negs ptr_casts narrow dyns lits late pn chk unal pclos iconsts early roots cpin
                marks later trans unsized_values named_values simds divs psc apb targs binops untold late_types env cparq goals proofs hid hidt
                unlike defs aldyn held seenp unasked saids binds tried noted pending tq wrong_move moving
                others need_size calls_told
            }
            other {
                // Set once.
                names // Tables, room that is used again, and what is the same for the whole crate.
                trees macs theirs sited home up scope pls tycache ncache notes scratch npool pool reached low leaning
                foreign fuel sigb sigf hy
                // Given before `reset` or set at the start of each body, or read only after something else says so.
                pointed_at p huge module self_ty b base_of telling results given_types let_types given_up taken right_operand origins watching ret lt ltps tl_on nominal_ty exact slo tl safe strict lnt sures odds by_ref stars
                refcasts nulls puts_off deferred jl wides wat wnext fast dr bdr unw pk d cinit argin cargs rdst found_types
                rems movev fatv wide cread unsz trial thunk openp relaxes mrlx opent own owna wh spec missed projs
                projp bare known stands chain implied sized rlx rlx_read rlx_impl own_rlx szd lf forever risk loose ufld within
                coro aout pt given_item unheld last_text whalf asked assigned_value
                // Of the declaration that a lenient go checks, which may begin anew for each part.
                parts
            }
        )
    }
}

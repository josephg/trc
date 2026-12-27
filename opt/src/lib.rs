//! The optimising pipeline of `max`, docs/design/max.md. It knows nothing of the rest of the compiler: a body comes in as a
//! [`func::Func`], and each stage is a plain fn from one to the next.
//!
//! What holds of a `Func` between any two stages, [`verify`] checks. What a stage may not change, how the body behaves,
//! [`interp`] can tell by running it before and after.
#![forbid(unsafe_code)]

pub mod allocate;
pub mod allocated;
pub mod build;
pub mod checks;
pub mod choice;
pub mod copies;
pub mod copy;
pub mod division;
pub mod entity;
pub mod func;
pub mod graph;
pub mod interp;
pub mod known;
pub mod lanes;
pub mod loops;
pub mod map;
pub mod memory;
pub mod place;
pub mod ranges;
pub mod show;
pub mod slots;
pub mod switch;
pub mod tail;
pub mod values;
pub mod vectorize;
pub mod verify;
pub mod ways;
pub mod x64;

/// What makes a body short: places become values, and nothing is done twice. Loops stay as they are.
pub fn shorten(f: &func::Func) -> func::Func {
    let f = memory::promote(&copies::forward(&values::simplify(f)));
    known::reuse(&values::simplify(&f))
}
/// All stages between the body as it comes and the last one, which knows the processor.
pub fn optimise(f: &func::Func) -> func::Func {
    let f = copies::forward(&values::simplify(f));
    let f = memory::promote(&f);
    let f = tail::to_loops(&f).unwrap_or(f);
    let f = values::simplify(&f);
    let f = known::reuse(&known::reuse(&f));
    let f = ways::shorten(&ranges::decide(&f));
    let f = loops::shape(&f);
    // An array that a loop went through may be nothing but its elements now.
    let f = memory::promote(&copies::forward(&known::reuse(&f)));
    let f = ranges::decide(&known::reuse(&values::simplify(&f)));
    let f = ways::shorten(&checks::ahead(&f));
    let f = choice::choose(&f);
    let f = copies::forward(&known::reuse(&f));
    let f = lanes::unite(&vectorize::vectorize(&f));
    switch::tables(slots::unite(values::align(&f)))
}

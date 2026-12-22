//! The `closures` profile: programs that use closures and fn values in the ways ordinary Rust does, and the same
//! programs with every closure written out as a capture struct with a method.
//!
//! Bodies are ropes of text, variables, calls and closures (`model::P`). The closure form prints them as source. The
//! hand-written form (`render::Printer` with `hand`) computes the captures of each closure, prints a struct with a
//! method `call` in its place, and one copy of each generic fn or type for each list of type arguments, since without
//! closures nothing generic could take them. So it has no closures, traits or type parameters, and exactly the
//! instances that a compiler has to make. Closures that become fn pointers turn into fns; fn pointers stay.
//!
//! Structure of a program: module `combi` has the helpers that take closures (stand-ins for `Iterator`, `slice` and
//! `Option`); `kinds` the types used as type arguments; all other modules have types with methods, fns, structs with a
//! callable field, tables of fn pointers, and generic items. `drive_N` in each module calls everything in it.
//!
//! `--instances` and `--uses` are about the generic items: fns over `T: Copy` and a fn item `F: Fn(&T) -> i64`, whose
//! bodies contain closures as others do. Use `i` of an item has type argument `i % instances`, so with fixed uses the
//! instances change nothing but type arguments. Calls of helpers with closures make an instance each in any case.
//!
//! Termination: fns only call fns generated before them, and the cost of each (calls, times the iterations around
//! them) is bounded. Stored numbers are kept small by `%`.
//!
//! **Assumptions about the mix.** SPEC 13.2 has 9.6 closures per 1000 expression nodes, which is about 14 per 1000
//! code lines. This profile has 64, more than four times as many, on purpose: at the real density they would hardly
//! be measured. The rest are guesses, since the corpus was not examined for them. The numbers are what three programs
//! of 20 kLOC have (`--mix` prints them for any program):
//! - 80% of the closures are arguments of a helper (instead of iterator methods and those of `Option`), 8% are bound to
//!   a variable and then called or passed, 3% are stored in a struct, 9% become fn pointers.
//! - 63% of the bodies are one expression, the others blocks of a few lines, some with `return` or more closures.
//! - 71% have one parameter, 20% two, 9% none. Types are written if the closure is bound to a variable, else rarely.
//! - 30% capture nothing, 42% one variable, 28% more; 78% of the captures are by shared reference, 13% by unique
//!   reference, 9% by value. 7% of the closures are `move`. 80% are Fn, 17% only FnMut, 3% only FnOnce.
//! - Lines per fn follow SPEC 13.2 (cut at 60); 70% of the fns are methods; one fn in twenty is generic, about as the
//!   9% of the corpus less those whose parameters have trait bounds, which this profile does not have.

mod gen;
mod model;
mod render;
mod vocab;

pub use gen::program;

#[derive(Clone)]
pub struct Cfg {
    pub seed: u64,
    /// Code lines of the generated modules in the closure form, without drivers, `combi` and `kinds`.
    pub lines: usize,
    /// Distinct type arguments of each generic item, 1..=MAX_INSTANCES.
    pub instances: usize,
    /// Uses of each generic item.
    pub uses: usize,
    pub handwritten: bool,
}

pub const MAX_INSTANCES: usize = 16;

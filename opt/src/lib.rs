//! The optimising pipeline of `max`, docs/design/max.md. It knows nothing of the rest of the compiler: a body comes in as a
//! [`func::Func`], and each stage is a plain fn from one to the next.
//!
//! What holds of a `Func` between any two stages, [`verify`] checks. What a stage may not change, how the body behaves,
//! [`interp`] can tell by running it before and after.
#![forbid(unsafe_code)]

pub mod allocate;
pub mod allocated;
pub mod build;
pub mod entity;
pub mod func;
pub mod graph;
pub mod interp;
pub mod memory;
pub mod place;
pub mod show;
pub mod values;
pub mod verify;
pub mod x64;

//! From checked bodies to instructions: the places of `core/body` become addresses and registers.
//!
//! It runs for bodies of which somebody wants the instructions. What it has to know of the compiler it asks through
//! `Target`, once for each type and each fn; `Rows` keeps the answers. The form of what it writes is `ir`.
#![forbid(unsafe_code)]

mod assembly;
mod atomics;
mod bits;
mod calls;
mod constants;
mod flow;
mod foreign;
mod glue;
mod intrinsics;
pub mod ir;
mod lower;
mod order;
mod owned;
mod places;
mod pointers;
pub mod resting;
mod rows;
mod soft;
mod states;
mod target;
mod wide;
mod write;

pub use glue::Glue;
pub use ir::Body;
pub use lower::{Lowered, Lowerer, Wanted};
pub use rows::{Class, Form, Passing, Row, Tail, Tells, Variant};
pub use soft::Soft;
pub use states::number_kind;
pub use target::{
    Assembly, CallBy, Callee, Check, Constants, Convention, Rest, Ends, Field, ForeignAbi, FormatArg, Input, Intrinsic,
    Known, LastField, Ordering, Overflow, Refused, Routine, Setting, Sum, Tags, Target, Unary, Unsized,
};

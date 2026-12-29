//! The lint `rust_2021_incompatible_closure_captures`: before edition 2021 a closure captures all of each variable,
//! since then only the parts that it uses. That may change when the rest is dropped, and whether the closure is `Send`,
//! `Clone` and so on. See `compute_2229_migrations` of rustc. Also `if_let_rescope`.

use super::{
    *,
};


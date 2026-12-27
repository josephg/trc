// options: --check-cfg cfg(docsrs)
//! The name of a condition that nobody knows, in what a macro makes for a constant: the evaluator lies idle when lints
//! are told, and what it has read must stay all the same.
macro_rules! chosen {
    () => {{
        if cfg!(nobody_knows_this) { 1 } else { 2 }
    }};
}
pub const LAST: u8 = chosen!();

//! A call with too few or too many arguments: which are missing, which are too many, and what to change. As
//! `report_arg_errors` of rustc (MIT or Apache-2.0), for calls where the others fit in their order. Only for errors.
use super::*;


/// The type of the value at `from`, which a label calls `found`.
pub fn full_name<'a>(g: &G, from: u32, found: &'a str) -> &'a str {
    match found.trim_matches('`') {
        "integer" => "{integer}",
        "floating-point number" => "{float}",
        "&str" if g.tok(from).kind() == k::STR => "&'static str",
        found => found,
    }
}

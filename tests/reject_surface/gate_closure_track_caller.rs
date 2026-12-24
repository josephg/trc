#![feature(stmt_expr_attributes)]
fn main() {
    let f = #[track_caller] || {}; //~ ERROR `#[track_caller]` on closures
    f();
}

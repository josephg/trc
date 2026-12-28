#![feature(stmt_expr_attributes)]
fn main() {
    let mut a = 1;
    #[cfg(any())]
    a = 2; //~^ ERROR
}

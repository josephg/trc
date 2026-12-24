fn f(a: Option<i32>) -> i32 { let x; if (a.is_some() && { x = 1; true }) { x } else {
 x //~ used binding `x`
} }
fn main() {}

trait T { fn f<const N: i32>(); }
impl T for i32 { fn f<const N: Self>() {} } //~ ERROR cannot use `Self` in const parameter type
fn main() {}

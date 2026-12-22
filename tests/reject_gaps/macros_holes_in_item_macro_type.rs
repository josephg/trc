// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for functions
macro_rules! h { ($t:ty) => { fn f(x: $t) {} } } h!((i64, _)); fn main() {}

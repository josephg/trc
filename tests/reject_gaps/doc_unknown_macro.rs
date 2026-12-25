macro_rules! b { ($d:expr) => { #[doc = $d] pub struct B; } } b!(a!()); fn main() {}

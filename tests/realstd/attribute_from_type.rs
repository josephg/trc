// A `ty` fragment that is a path may be the name of an attribute or of what is derived, as in icu_locale_core.
macro_rules! with { ($a:ty, $d:ty, $n:ident) => { #[$a] #[derive($d, Debug)] struct $n(u8); } }
with!(non_exhaustive, Clone, A);
fn main() { let a = A(1); println!("{:?}", a.clone()); }

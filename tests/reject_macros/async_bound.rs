macro_rules! d { ($t:ty) => { }; (impl $c:ident Trait) => {}; (dyn $c:ident Trait) => {}; (impl async) => {} } d! { impl async Trait } fn main() {}

// rustc: error[E0050]: method `clone` has 2 parameters but the declaration in trait `clone` has 1
struct D; impl Clone for D { fn clone(&self, x: u8) -> D { D } }

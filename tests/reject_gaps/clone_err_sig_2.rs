// rustc: error[E0053]: method `clone` has an incompatible type for trait
struct D; impl Clone for D { fn clone(self) -> D { self } }

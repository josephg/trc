// rustc: error[E0119]: conflicting implementations of trait `Clone` for type `&D`
struct D; impl Clone for &D { fn clone(&self) -> Self { *self } }

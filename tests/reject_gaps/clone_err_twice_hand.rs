// rustc: error[E0119]: conflicting implementations of trait `Clone` for type `D`
struct D(u8); impl Clone for D { fn clone(&self) -> D { loop {} } } impl Clone for D { fn clone(&self) -> D { loop {} } }

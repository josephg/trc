// rustc: error[E0119]: conflicting implementations of trait `Clone` for type `D`
#[derive(Clone)] struct D(u8); impl Clone for D { fn clone(&self) -> D { loop {} } }

// rustc: error[E0119]: conflicting implementations of trait `Clone` for type `D<u8>`
struct D<T>(T); impl<T> Clone for D<T> { fn clone(&self) -> Self { loop {} } } impl Clone for D<u8> { fn clone(&self) -> Self { loop {} } }

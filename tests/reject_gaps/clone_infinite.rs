// rustc: error[E0275]: overflow evaluating the requirement `W<W<W<W<W<W<W<_>>>>>>>: Clone`
struct W<T>(*const T); impl<T> Clone for W<T> where W<W<T>>: Clone { fn clone(&self) -> Self { loop {} } } fn main() { let x = 3u8; W(&x).clone(); }

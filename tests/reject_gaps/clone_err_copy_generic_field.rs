// rustc: error[E0204]: the trait `Copy` cannot be implemented for this type
struct D<T>(T); impl<T> Copy for D<T> {} impl<T> Clone for D<T> { fn clone(&self) -> Self { loop {} } }

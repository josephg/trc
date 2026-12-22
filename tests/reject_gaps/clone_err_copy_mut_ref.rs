// rustc: error[E0204]: the trait `Copy` cannot be implemented for this type
struct D<'a>(&'a mut u8); impl<'a> Copy for D<'a> {} impl<'a> Clone for D<'a> { fn clone(&self) -> Self { loop {} } }

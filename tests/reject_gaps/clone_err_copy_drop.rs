// rustc: error[E0184]: the trait `Copy` cannot be implemented for this type; the type has a destructor
struct D(u8); impl Copy for D {} impl Clone for D { fn clone(&self) -> D { loop {} } } impl Drop for D { fn drop(&mut self) {} }

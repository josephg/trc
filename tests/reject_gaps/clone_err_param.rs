// rustc: error[E0210]: type parameter `T` must be used as an argument to some local type (e.g., `MyStruct<T>`)
impl<T> Clone for T { fn clone(&self) -> T { loop {} } }

// rustc: error[E0117]: only traits defined in the current crate can be implemented for arbitrary types
struct D; impl Clone for (D, D) { fn clone(&self) -> (D, D) { loop {} } }

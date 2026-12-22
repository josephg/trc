// rustc: error[E0117]: only traits defined in the current crate can be implemented for primitive types
impl Clone for u8 { fn clone(&self) -> u8 { 3 } }

pub trait Show { const K: i64 = 1; fn show(&self) -> i64; }
pub fn twice<T: Show>(t: &T) -> i64 { t.show() * 2 + T::K }

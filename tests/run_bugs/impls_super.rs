trait A<T> {} trait B<T>: A<T> {} trait O {} impl<U: B<u8>> O for U {} impl O for i32 {} impl A<u16> for i32 {} fn main() {}

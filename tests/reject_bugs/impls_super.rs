trait Super {} trait Sub<T>: Super {} trait O<T> {} impl<T, U: Sub<T>> O<T> for U {} impl<T> O<T> for () {} impl Super for () {} fn main() {}

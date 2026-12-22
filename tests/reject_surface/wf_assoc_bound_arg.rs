trait M<T: Copy> {} trait N { type A: M<String>; } struct String; fn main() {}

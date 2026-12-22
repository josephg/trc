trait A {} struct S<T = i32, U: A = i32>(T, U); fn main() { let x: S<i32, i32>; }

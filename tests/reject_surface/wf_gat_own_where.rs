trait T { type A<X> where X: Copy, Self: Copy; } struct N; impl T for N { type A<X> = i32 where X: Copy; } fn main() {}

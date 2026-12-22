trait T { type A where Self: Copy; } struct N; impl T for N { type A = i32; } fn main() {}

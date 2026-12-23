trait T { type B; } struct N; impl T for u8 { type B = u8 where N: Copy; } fn main() { }

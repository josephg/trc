trait T { type A; } struct B; impl T for B where <B as T>::A: T { type A = (); } struct F { f: <B as T>::A } fn main() {}

trait T { type A; } struct B; struct C; impl T for B { type A = <C as T>::A; } impl T for C { type A = <B as T>::A; } fn main() { let x: <B as T>::A; }

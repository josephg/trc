// E0446: a private type as an associated type of a public trait
mod a {
    struct P;
    pub trait T { type A; }
    impl T for i32 { type A = P; } //~
}
fn main() { let _x: i32 = 1; }

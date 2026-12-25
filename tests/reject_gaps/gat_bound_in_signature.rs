trait O { type Ty<T: Copy>; } impl O for () { type Ty<T: Copy> = T; }
fn f(_: <() as O>::Ty<String>) {}
fn main() {}

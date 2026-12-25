trait O { type Ty<T: Copy>; } impl O for () { type Ty<T: Copy> = T; }
struct W { _a: <() as O>::Ty<String> }
fn main() {}

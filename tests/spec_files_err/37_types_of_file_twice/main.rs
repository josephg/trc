// E0308: one file as two modules makes two types
#[path = "s.rs"] mod a;
#[path = "s.rs"] mod b;
fn main() {
    let _x: a::S = b::S; //~
}

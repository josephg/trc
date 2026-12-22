// E0583: the child of a file loaded by `#[path]` is looked for beside it
#[path = "sub/a.rs"] mod a;
fn main() {}

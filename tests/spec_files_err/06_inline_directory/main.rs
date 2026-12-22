// E0583: a file inside an inline module is looked for in a directory of that name
mod i {
    mod a; //~
}
fn main() {}

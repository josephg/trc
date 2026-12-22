// -: the file that `#[path]` names is missing; the usual names do not help
#[path = "nowhere.rs"]
mod a; //~
fn main() {}

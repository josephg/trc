// E0765: what is off leaves a string open
fn main() {}
#[cfg(off)] const S: &str = "; //~

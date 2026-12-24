// error: cannot glob-import a module into itself
use self::*;
fn main() {}

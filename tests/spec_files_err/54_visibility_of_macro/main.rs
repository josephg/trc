// E0432: `use` of a macro that was not re-exported, from another file
mod a;
use a::m; //~
fn main() { let _x = m!(); }

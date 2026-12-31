// Fns with `...` that no program may have.
async unsafe extern "C" fn both(x: isize, _: ...) {} //~ ERROR functions cannot be both `async` and C-variadic
unsafe extern "C" fn unnamed(...) {} //~ ERROR missing pattern for `...` argument
const unsafe extern "C" fn early(_: ...) {} //~ ERROR c-variadic const function definitions are unstable
fn main() {}

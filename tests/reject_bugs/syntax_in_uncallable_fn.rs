// Nobody can call `f`, but its body has to be Rust.
trait Never {}
struct Name;
fn f(n: Name)
where
    for<'a> Name: Never,
{
    n._(); //~ ERROR no method named `_` found for struct `Name` in the current scope
}

fn main() {}

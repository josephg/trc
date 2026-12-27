// Nobody can call `f`, but its body has to be right.
trait Never {}
struct Name;
fn f()
where
    for<'a> Name: Never,
{
    let x = _; //~ ERROR in expressions, `_` can only be used on the left-hand side of an assignment
}

fn main() {}

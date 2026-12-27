// What a `cfg` cuts out has to be Rust all the same.
#[cfg(false)]
fn f(n: Name) {
    n.await;
    n.r#fn();
    n.super();
    n._(); //~ ERROR unexpected token: `_`
}

fn main() {}

// edition: 2018
// Whether it matters when a value is dropped was asked without end for a type that is in itself.
#![deny(if_let_rescope, rust_2021_incompatible_closure_captures)]

struct Tree {
    kids: Vec<Tree>,
    first: Option<Box<Tree>>,
}
struct Loud;
impl Drop for Loud {
    fn drop(&mut self) {}
}
struct Noisy {
    kids: Vec<Noisy>,
    end: (Box<Noise>, u8),
}
enum Noise {
    More(Box<Noisy>),
    Last(Loud),
}

fn tree() -> Tree {
    Tree { kids: vec![], first: None }
}
fn noisy() -> Noisy {
    loop {}
}

fn main() {
    if let Some(x) = tree().kids.first() {
        drop(x.first.is_some());
    } else {
        println!("none");
    }
    if let Some(x) = noisy().kids.first() { //~ ERROR
        drop(matches!(*x.end.0, Noise::Last(_)));
    } else {
        println!("none");
    }
    let quiet = (tree(), 1);
    let c = move || drop(quiet.0);
    c();
    let loud = (noisy(), noisy());
    let c = move || drop(loud.0); //~ ERROR
    c();
}

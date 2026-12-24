fn f(o: Option<String>) { match o { Some(s) => drop(s), None => {} }
 drop(o); //~ use of partially moved value
}
fn main() {}

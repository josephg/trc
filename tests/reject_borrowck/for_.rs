fn f(v: Vec<i32>) { for _ in v {}
 v.len(); //~ borrow of moved value
}
fn main() {}

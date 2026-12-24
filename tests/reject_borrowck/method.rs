fn f(v: Vec<i32>) { for _ in v.into_iter() {}
 v.len(); //~ borrow of moved value
}
fn main() {}

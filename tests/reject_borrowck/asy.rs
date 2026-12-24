async fn g(_: String) {}
async fn f(s: String) { g(s).await;
 g(s).await; //~ use of moved value
}
fn main() {}

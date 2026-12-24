struct S;
trait T { type A; }
enum E { V(<&'static S as T>::A) }
fn main() {}

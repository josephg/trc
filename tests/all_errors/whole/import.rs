// What could be imported for a name that is not found.
use std::fmt;
mod a {
    pub struct Own;
    pub enum Kind {
        One(u8),
        Two,
    }
    pub mod b {
        pub fn own_fn() {}
        pub struct Own;
        pub trait Used {}
    }
    mod private {
        pub struct Hid;
        pub fn hidden() {}
    }
    mod second {
        pub fn hidden() {}
    }
    pub fn g() {
        HashMap::<u8, u8>::new();
    }
}
struct Mine;
impl Display for Mine {}
impl Used for Mine {}
fn f(a: HashMap<u8, u8>, b: Arc<u8>, c: Own) {}
fn values() {
    own_fn();
    let _ = One(1);
    let _ = Two;
    swap(1, 2);
    let _ = PathBuf::new();
    max(1, 2);
    let _ = PI;
}
fn types() {
    let _: Ordering;
    let _: NonNull<u8>;
    let _: Entry<u8>;
    let _: fmt::Path;
}
fn private() {
    hidden();
    let _: Hid;
}
fn main() {}

// E0364: `pub use` of a private struct
mod a {
    struct S;
    pub use self::S as T; //~
}
fn main() {}

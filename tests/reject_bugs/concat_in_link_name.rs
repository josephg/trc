extern "C" {
    #[link_name = concat!("a" "b")] //~ ERROR expected token: `,`
    fn f();
}
fn main() {}

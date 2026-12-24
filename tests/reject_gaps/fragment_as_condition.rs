macro_rules! foo {
    ($e:expr) => {
        #[cfg_attr(all(), $e)] //~ ERROR
        fn foo() {}
    };
}
foo!(inline);
fn main() {}

// An expression is no name of an attribute, though it looks like one.
macro_rules! foo {
    ($e:expr) => {
        #[$e] //~ ERROR
        fn foo() {}
    };
}
foo!(inline);
fn main() {}

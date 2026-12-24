macro_rules! m {
    ($e:expr) => {
        #[$e] //~ ERROR
        fn f() {}
    };
}
m!(inline(always));

fn main() {}

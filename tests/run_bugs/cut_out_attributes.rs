// Odd attributes that are right, in what a `cfg` cuts out.
#[cfg(any())]
mod valid {
    #![a::b(c d)]
    #[unsafe(link_section = concat!("a", "b"))]
    #[crate::a = 1 + 2]
    #[::a{ x y }]
    #[self]
    fn f(#[r#fn = "x"] _: u8) {}
}
macro_rules! with {
    ($m:meta $i:item) => {
        #[cfg(any())]
        mod n {
            #[$m]
            $i
        }
    };
}
with! { doc = "a" fn f() {} }
fn main() {
    println!("ok");
}

pub mod low;
fn g() -> u32 {
    1
}
const T: &str = r#"
}
mod no;
#[path = "no.rs"]
mod low;
mod x {
    #![no_std]
}
"#;
file! { made }
include!("items.rs");
#[path = "side.rs"]
mod side;
pub fn f() -> u32 {
    g() + low::f() + made::f() + side::f() + item() + T.len() as u32
}

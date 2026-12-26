// An attribute makes a macro whose expansion has items in a block. Its calls, in the rules of another macro as well,
// are in bodies: the usdt crate. There the only calls are by a name that is given to that macro.
//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
#[proc_macro_attribute] pub fn provider(_: TokenStream, input: TokenStream) -> TokenStream {
    let name = input.into_iter().nth(1).unwrap();
    format!("pub(crate) mod {name} {{
        macro_rules! probe {{
            ($f:expr) => {{ {{ static COUNT: u8 = 3; fn add(x: u8) -> u8 {{ x + COUNT }} if COUNT > 2 {{ add($f()) }} else {{ 0 }} }} }};
        }}
        pub(crate) use probe;
    }}").parse().unwrap()
}
//@ main.rs: m
struct A;
macro_rules! when { ({ $($body:tt)* }) => { $($body)* }; }
macro_rules! define {
    ($probe:ident $data:ident) => {
        when! {{
            #[m::provider]
            mod probes {}
            impl $data { fn fire(x: u8) -> u8 { probes::$probe!(|| { let y = x; y * 2 }) } }
        }}
    };
}
define! { probe A }
fn main() { println!("{}", A::fire(5)); }

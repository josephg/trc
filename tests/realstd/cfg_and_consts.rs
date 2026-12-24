// `cfg` in tuples; const closures that constants call; macros that end with a `;`.
#![feature(const_closures, const_trait_impl, link_cfg, rustc_attrs)]
#![allow(semicolon_in_expressions_from_macros, incomplete_features, internal_features)]

const FIVE: u8 = (const |x: u8| x + 1)(4);
const fn six() -> u8 {
    (const || 6)()
}
const SIX: u8 = six();

const trait Turn {
    fn turn(self) -> u8;
}
const trait Twice: Sized {
    #[rustc_do_not_const_check]
    fn twice<U: Turn>(self, other: U) -> String {
        format!("{}", other.turn())
    }
}
struct A;
impl Turn for A {
    fn turn(self) -> u8 {
        9
    }
}
impl Twice for u8 {}

// The braces of the constant are not those of the trait.
trait Bytes: std::ops::Deref<Target = [u8; { 1 + 1 }]> {}
impl Bytes for Box<[u8; 2]> {}
fn sum(b: impl Bytes) -> u8 {
    b.iter().sum()
}

macro_rules! yes {
    () => {
        true;
    };
}

#[link(name = "not_there", cfg(false))]
unsafe extern "C" {}

fn main() {
    let () = (#[cfg(false)] 341,);
    let t = (#[cfg(false)] 1, 2, 3);
    let u = (#[cfg(true)] 1, #[cfg(false)] 2);
    println!("{t:?} {u:?}");
    println!("{FIVE} {SIX}");
    println!("{} {}", 1u8.twice(A), sum(Box::new([1, 2])));
    let f = |a: u8, b: u8| a - b;
    println!("{}", f(9, 1, #[cfg(false)] 6));
    #[cfg(not(target_arch = "wasm32"))]
    unsafe {
        std::arch::asm!(
            "nop",
            #[cfg(false)]
            "no {x}",
            #[cfg(true)]
            "nop",
            #[cfg(false)]
            x = const 5,
            options(nomem),
            #[cfg(false)]
            options(nomem),
        );
    }
    let y = yes!();
    println!("{y}");
}

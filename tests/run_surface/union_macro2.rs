#![feature(decl_macro, const_trait_impl)]
// `union` is a keyword only before a name: in `macro` items, as the name of one, beside items that macros make.
mod lib {
    #[derive(Clone, Copy)] #[repr(C)] pub union Bits { f: f32, u: u32 }
    impl Bits { pub fn new(f: f32) -> Bits { Bits { f } } }
    // The fields are private, the `macro` may use them.
    pub macro bits($f:expr) { unsafe { Bits { f: $f }.u } }
    pub macro read($b:expr) { unsafe { $b.u } }
    pub macro make($n:ident, $a:ident, $b:ident) { #[repr(C)] pub union $n { pub $a: u16, pub $b: [u8; 2] } }
    pub macro local() {{ #[repr(C)] union Own { a: u32, b: u8 } let mut x = Own { a: 0 }; x.b = 5; unsafe { x.a as u8 | x.b } }}
    pub macro union($e:expr) { $e + 1 }
    pub macro item($i:item) { $i }
}
lib::make!(Two, a, b);
lib::item! { union Three { x: u8, #[allow(unused)] y: i8 } }
lib::item! { const trait Get { fn get(&self) -> u8; } }
lib::item! { const impl Get for Three { fn get(&self) -> u8 { unsafe { self.x } } } }
macro both { ($union:ident) => { $union + 1 }, (union $n:ident) => { { union $n { a: u8 } unsafe { $n { a: 4 }.a } } } }
const G: u8 = Three { x: 9 }.get();
fn main() {
    use lib::union;
    let union = 3;
    assert!(lib::bits!(1.0) == 0x3f80_0000 && lib::read!(lib::Bits::new(2.0)) == 0x4000_0000);
    assert!(unsafe { Two { a: 0x0101 }.b[1] } == 1 && lib::local!() == 5);
    assert!(union!(union) == 4 && both!(union) == 4 && both!(union Four) == 4 && G == 9);
}

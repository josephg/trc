// The same as small_rejections.rs, for features that are not stable.
#![feature(builtin_syntax, concat_bytes, dropck_eyepatch, type_alias_impl_trait, type_ascription)]
#![allow(incomplete_features, internal_features)]

const FOUR: u8 = builtin # type_ascribe(4, u8);

// An impl of an opaque type, and what it is.
struct Foo<T>(T);
impl Foo<u32> {
    fn method() -> i32 {
        7
    }
    fn half(self) -> u32 {
        self.0 / 2
    }
}
type Bar = impl Sized;
#[define_opaque(Bar)]
fn bar() -> Bar {
    42_u32
}
impl Foo<Bar> {
    #[define_opaque(Bar)]
    fn foo() -> (i32, u32) {
        let x = Self(bar());
        (Self::method(), Self::half(x))
    }
}

// A pattern says what it is.
fn pair(again: bool) -> impl Copy {
    if again {
        let (a, b) = pair(false);
        println!("{} {}", a + 1, b);
    }
    (5u32, "foo")
}

// Only a lifetime may dangle.
struct Loud<'a>(u32, &'a String);
unsafe impl<#[may_dangle] 'a> Drop for Loud<'a> {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn main() {
    let v = builtin # type_ascribe([1u8, 2].iter().cloned().collect(), Vec<_>);
    println!("{v:?} {FOUR}");
    let mut w = Vec::new();
    builtin # type_ascribe(w, Vec<u16>) = vec![1, 2, 3];
    println!("{w:?} {}", builtin # type_ascribe(w.len(), usize) + 1);

    let b: &[u8; 13] = concat_bytes!(b'A', b"BC", [68, b'E', 70], [b'G'; 1], [72; 2], [73u8; 3], [65; 0], b"\xff");
    println!("{b:?} {}", concat_bytes!().len());

    println!("{:?}", Foo::<Bar>::foo());
    pair(true);

    let (last, loud);
    last = "last".to_string();
    loud = Loud(3, &last);
    println!("{}", loud.1);
}

// Where an error is told, and in which words.
trait Tr {}
struct Foo<T: Tr> {
    x: T,
    y: u8,
}
enum En<T: Tr> {
    W { x: T },
}
struct S;

fn closures() {
    loop {
        || {
            1;
        }
    }
}

fn closure_without_block() {
    for _ in 0..1 {
        || 5
    }
}

fn nothing_there() {
    <()>::hello();
    <S>::hello();
    <u8>::hello();
    <[u8]>::hello();
    <&u8>::hello();
}

fn fields() {
    let _f = Foo { y: 1, x: 3 };
    let _g = Foo::<u8> { x: 3, y: 1 };
    let _h = En::W { x: 3 };
}

macro_rules! none {
    ($e:expr) => {
        match $e {}
    };
}

fn in_a_macro(a: (S, u8)) {
    none!(0u8);
    none!((a.0));
    none!(a.1);
}

fn main() {
    closures();
    closure_without_block();
    nothing_there();
    fields();
    in_a_macro((S, 1));
}

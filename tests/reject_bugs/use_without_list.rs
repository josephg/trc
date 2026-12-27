fn f<'a>(x: &'a u8) -> impl Sized + use/'a> { //~ ERROR expected `<`, found `/`
    x
}

fn main() {}

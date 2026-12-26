// flags: -g
// The name of a fn with a constant of a struct in it, for `-g`: making it added an object to those that were placed in
// a wasm program already.
#![feature(adt_const_params)]
#![allow(incomplete_features)]
use std::marker::ConstParamTy;

#[derive(PartialEq, Eq, ConstParamTy, Clone, Copy, Debug)]
struct Size {
    high: u32,
    kind: Kind,
}

#[derive(PartialEq, Eq, ConstParamTy, Clone, Copy, Debug)]
enum Kind {
    Flat,
    Deep { by: i64 },
}

impl Size {
    const LOW: Size = Size { high: 1, kind: Kind::Flat };
    const HIGH: Size = Size { high: 9, ..Self::LOW };
}

struct Room<const S: Size = { Size::HIGH }>;

impl<const S: Size> Room<S> {
    fn size() -> Size {
        S
    }
}

fn main() {
    println!("{:?}", <Room>::size());
    println!("{:?}", Room::<{ Size { high: 2, kind: Kind::Deep { by: -3 } } }>::size());
}

trait X {
    type U: PartialEq<Self>;
}

fn f(_: &dyn X<U = u32>) {} //~ ERROR

fn main() {}

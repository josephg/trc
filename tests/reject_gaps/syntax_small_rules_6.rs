trait T<X> {
    type I;
}

fn f<A, B: T<I = (), A>>() {} //~ ERROR

fn main() {}

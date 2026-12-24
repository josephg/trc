fn f<Q>(_: Q) -> u8 {
    enum Q { A = 7 }
    {
        use Q::A; //~ ERROR
        A as u8
    }
}
fn main() { f(1); }

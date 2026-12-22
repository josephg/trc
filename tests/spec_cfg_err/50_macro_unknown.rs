// E0539: `cfg!` with an unknown operator
fn main() {
    let _x = cfg!(xor(a)); //~
}

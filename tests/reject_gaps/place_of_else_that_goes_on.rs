fn main() {
    let Some(_x) = Some(1) else { //~ ERROR
        2
    };
}

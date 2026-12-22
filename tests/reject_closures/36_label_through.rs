fn main() {
    'a: loop {
        let f = || loop {
            continue 'a;
        };
    }
}

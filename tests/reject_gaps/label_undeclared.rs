fn main() {
    'outer: loop {
        break
            'inner; //~ ERROR
    }
}

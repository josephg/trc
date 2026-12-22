fn cp<F: Copy>(_f: F) {}
fn main() {
    let mut n = 1;
    cp(|| n += 1);
}

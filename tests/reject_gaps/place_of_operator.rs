// An operator without an impl is blamed itself, not the end of what is on its right.
struct Meters(u32);

fn main() {
    let far = Meters(1)
        + //~ ERROR
        match far_away() {
            true => Meters(2),
            false => Meters(3),
        };
}

fn far_away() -> bool {
    true
}

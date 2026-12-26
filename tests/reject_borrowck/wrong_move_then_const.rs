// A move that is wrong is told when the body is read. This one has another error behind it, and nothing of it may be
// told in the constants that the same thread reads next.
struct Holder(String);
static HELD: Holder = Holder(String::new());

fn first(x: &&'static Holder) -> u8 {
    let Holder(_moved) = HELD;
    let wrong: u8 = "text"; //~ ERROR
    wrong
}

const LIMIT: u32 = {
    let mut i = 0;
    while i < 3 {
        i += 1;
    }
    i
};

trait Limits {
    const MOST: String = {
        let text = String::new();
        text
    };
}

fn main() {
    const INNER: u32 = {
        let mut sum = 0;
        sum += LIMIT;
        sum
    };
    println!("{}", INNER);
}

// Values that nothing reads.
#![deny(unused_assignments)]
#![allow(dead_code)]

fn a() {
    let mut x = 3; //~ ERROR value assigned to `x` is never read
    x = 4;
    println!("{x}");
}

fn b(mut n: u8) { //~ ERROR value passed to `n` is never read
    n = 4;
    println!("{n}");
}

fn c(mut n: u8) {
    println!("{n}");
    if n == 1 {
        n = 4; //~ ERROR value assigned to `n` is never read
    }
}

// Those are read.
fn d(c: bool) {
    let mut x = 0;
    for i in 0..3 {
        println!("{x}");
        x = i;
    }
    let mut y = 1;
    for i in 0..3 {
        y = 2;
        if c {
            break;
        }
        y = i;
    }
    println!("{y}");
    let mut z = 1;
    let mut f = || z = 2;
    f();
    println!("{z}");
    let mut w = 1;
    w = w + 1;
    println!("{w}");
}

fn main() {}

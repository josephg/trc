// A `let` without a value: only its variables need a size.
#![allow(dead_code, unused)]
mod p0 {
    pub fn main() {
        let (_, _): (u8, str);
        println!("x");
    }
}
mod p1 {
    pub fn main() {
        let (_a, _): (u8, str);
        println!("x");
    }
}
mod p2 {
    struct S {
        a: u8,
        b: [u8],
    }
    pub fn main() {
        let S { a, .. }: S;
        a = 1;
        println!("{}", a);
    }
}
mod p3 {
    struct S {
        a: u8,
        b: [u8],
    }
    pub fn main() {
        let S { a, b: _ }: S;
        a = 1;
        println!("{}", a);
    }
}
mod p4 {
    pub fn main() {
        let (_): str;
        println!("x");
    }
}
mod p5 {
    pub fn main() {
        let (_, (_, _)): (u8, (u8, dyn std::fmt::Debug));
        println!("x");
    }
}
fn main() {
    p0::main();
    p1::main();
    p2::main();
    p3::main();
    p4::main();
    p5::main();
}

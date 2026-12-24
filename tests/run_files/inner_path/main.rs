// Where files are: `#![path]` in a module, and `#[path]` before one in a body, for what macros in it declare.
mod a {
    #![path = "dir"]
    pub mod one;
    #[path = "sub"]
    pub mod middle { #[path = "two.rs"] pub mod other; pub mod two; }
}
#[path = "dir"]
mod b { #![path = "nowhere"] pub mod one; }
fn main() {
    print!("{} {} {} {}", a::one::f(), a::middle::other::f(), a::middle::two::f(), b::one::f());
    #[path = "dir"]
    mod c {
        pub mod one;
        pub mod sub { pub mod two; }
        macro_rules! m { ($($n:ident)*) => { $(pub mod $n;)* }; }
        pub mod late { m! {} #[path = "one.rs"] pub mod x; }
    }
    #[path = "dir"]
    mod d { macro_rules! m { () => { pub mod one; pub mod sub { pub mod two; } } } m!(); }
    println!(" {} {} {} {}", c::one::f(), c::sub::two::f(), d::one::f(), d::sub::two::f());
}

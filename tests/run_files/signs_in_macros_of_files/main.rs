// `<-` and `...` are one token for macros in whatever file these are, and whoever writes them.
#[macro_use]
mod before;
mod named;
#[path = "elsewhere/other.rs"]
mod by_path;
include!("included.rs");
// One that a macro makes, which is in another file.
make!(made, $);
macro_rules! passes { ($($t:tt)*) => { (before!($($t)*), named!($($t)*), by_path!($($t)*), included!($($t)*), made!($($t)*)) }; }
fn main() {
    println!("{} {} {}", before!("a", ...), before!(x <- y), before!(x < - y));
    println!("{} {} {}", crate::named!("a", ...), named!(x <- y), named!(.. .));
    println!("{} {} {}", crate::by_path!("a", ...), by_path!(x <- y), by_path!(x < - y));
    println!("{} {} {}", included!("a", ...), included!(x <- y), included!(.. .));
    println!("{} {} {}", made!("a", ...), made!(x <- y), made!(x < - y));
    println!("{:?} {:?} {:?}", passes!(x <- y), passes!("a", ...), passes!(x < - y));
    println!("{} {}", named::calls(), by_path::calls());
}

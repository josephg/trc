// `<-` and `...` are one token for a macro, and `< -` and `.. .` are two.
macro_rules! count { ($a:tt) => { 1 }; ($a:tt $b:tt) => { 2 }; ($a:tt $b:tt $c:tt) => { 3 }; ($($a:tt)*) => { "more" }; }
macro_rules! texts { ($($a:tt)*) => { [$(stringify!($a)),*] }; }
macro_rules! arrow { ($a:ident < - $b:expr) => { "two" }; ($a:ident <- $b:expr) => { "one" }; }
macro_rules! dots { (. $a:tt) => { "1 and 2" }; (.. .) => { "2 and 1" }; (...) => { "one" }; ($($a:tt)*) => { "none" }; }
macro_rules! between { ($($a:ident)<-+) => { [$(stringify!($a)),*] }; ($($a:ident)...+ ;) => { texts!($($a)...+) }; }
macro_rules! assign { ($($a:ident <- $b:expr;)*) => { $(let $a = $b;)* println!("{:?}", ($($a),*)); }; }
macro_rules! declare { ($last:tt) => { extern "C" { fn snprintf(to: *mut i8, n: usize, format: *const i8, $last) -> i32; } }; }
macro_rules! less { ($a:tt $b:expr) => { 1 $a $b }; }
macro_rules! pass { ($($a:tt)*) => { ($(count!($a)),*) }; }
macro_rules! through { ($a:ident) => { (arrow!($a <- 3), arrow!($a < - 3), dots!(...), dots!(.. .), count!(<-), again!($a ...)) }; }
macro_rules! again { ($a:ident $dots:tt) => { (dots!($dots), pass!([$dots] <- ...), texts!($a <- $dots)) }; }
macro_rules! makes { ($d:tt) => { macro_rules! made { ($d a:ident <- $d b:expr) => { arrow!($d a <- $d b) }; ($d($d a:tt)*) => { "none" }; } }; }
makes!($);
declare!(...);
fn main() {
    println!("{} {} {} {} {}", count!(<-), count!(< -), count!(...), count!(.. .), count!(a <- 1));
    println!("{:?} {:?}", texts!(a <- -1 ... b), texts!(a < -1 .. .b));
    println!("{} {}", arrow!(x <- 3), arrow!(x < - 3));
    println!("{} {} {} {}", dots!(...), dots!(.. .), dots!(. ..), dots!(. . .));
    println!("{:?} {:?}", between!(a <- b <- c), between!(a ... b;));
    assign! { x <- 1; y <- -2; }
    println!("{:?} {}", pass!(<- ... ..=), less!(< -3));
    println!("{:?} {} {}", through!(x), made!(x <- 1), made!(x < - 1));
    let mut to = [0; 8];
    let n = unsafe { snprintf(to.as_mut_ptr(), 8, c"%d-%d".as_ptr().cast(), 1i32, 23i32) };
    println!("{n} {:?}", &to[..5]);
}

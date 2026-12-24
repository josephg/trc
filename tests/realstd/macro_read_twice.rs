// Macro calls that are expanded to look ahead, and again when they are read: the borrow checker takes the second. Found by macrofuzz.
#[macro_export]
macro_rules! op { ($a:tt; ) => { 5 $a 3 } }
macro_rules! nil { () => {} }
macro_rules! show { ($e:expr) => { { let v = $e; println!("{v}"); } } }
macro_rules! gone { ($e:expr) => { drop($e) } }
macro_rules! define { ($n:ident $($e:expr)?) => { macro_rules! $n { () => { $($e)? } } } }
macro_rules! further { ($n:ident $e:expr) => { define!{$n $e} } }
macro_rules! len { ($e:expr) => { { $e.len() } } }
fn main() {
    macro_rules! call { () => ((crate::op!(|; ));) }
    call!{} call!{}
    let (s, t) = (String::from("a"), String::from("b"));
    let x = { call!{} s.clone() };
    gone!{s} show!{t}
    let a = [1, 2, 3];
    println!("{x} {}", a[len!(x)]);
    let y = { op!(-; ) }; nil!{} nil!{}
    let z: i32 = { define!{nothing} nothing!{} 5 };
    println!("{y} {z} {} {}", { define!{q 7} q!{} }, { further!{q 8} q!{} });
}

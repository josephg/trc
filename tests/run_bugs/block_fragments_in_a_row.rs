// A block matched as `expr` is a statement without a `;`, also behind another one (`join_io!` of sea-query).
macro_rules! join {
    ($i:ident, $x:ident $(, first $f:expr)?, join $j:expr, do $d:expr $(, last $l:expr)?) => {
        if let Some($x) = $i.next() { $($f)? $d for $x in $i { $j $d } $($l)? }
    };
}
macro_rules! two { ($a:expr, $b:block, $c:expr) => { $a $b $c $c (); $b $a $c }; }
macro_rules! outer { ($a:expr, $b:expr) => { two!($a, { () }, $b); }; }
fn main() {
    let mut s = String::new();
    let mut i = [1, 2, 3].iter();
    join!(i, x, first { s.push('f') }, join { s.push(','); }, do { match x { 1 => s.push('1'), _ => s.push_str(&x.to_string()) } }, last { s.push('.') });
    let mut i = "ab".chars();
    join!(i, c, join if s.len() > 3 { s.push('+') } else { s.push('-') }, do for _ in 0..2 { s.push(c) });
    two!({ s.push('x'); }, { s.push('y'); }, match s.len() { 0 => (), _ => s.push('z') });
    outer!({ s.push('p') }, unsafe { s.as_mut_vec().push(b'q') });
    println!("{s}");
}

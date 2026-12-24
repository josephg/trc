// A block that a macro was given, and its cast, as a condition. Found by macrofuzz.
macro_rules! small { ($b:block) => { if $b as i32 <= 2 { println!("small") } else { println!("large") } } }
macro_rules! count { ($i:ident $b:block) => { while $b as i32 <= 2 { println!("{}", $i); $i += 1; } } }
fn main() {
    small!({ 1u8 });
    small!({ small!({ 9u8 }); 3u8 });
    let mut i = 0u8;
    count!(i { i });
    if { i } as i32 == 3 { println!("three"); }
}

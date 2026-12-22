// A label may be a keyword if it is raw.
macro_rules! m { ($l:lifetime) => { $l: loop { break $l; } } }
fn main() {
    let mut n = 0;
    'r#while: loop { loop { n += 1; if n == 3 { break 'r#while; } continue 'r#while; } }
    let x = 'r#fn: { if n == 3 { break 'r#fn 7; } 8 };
    m!('r#loop);
    'a: loop { 'r#a: loop { break 'a; } break; }
    assert!(x == 7 && n == 3);
}

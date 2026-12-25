// An alias is only looked at where it is used: these do not hold, and nobody asks.
#![allow(dead_code, type_alias_bounds)]
type NoSize = Vec<str>;
type Fails = [u8; 1 - 2 + 1];
trait Out { type O; }
struct Holds<T: Copy>(T);
type NotCopy = Holds<String>;
// A bound that never holds counts within the type.
struct Lasting<'a>(&'a str) where Self: Sized, str: ToOwned;
fn main() { println!("{}", Lasting("ok").0); }

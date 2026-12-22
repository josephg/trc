// What only unreachable fns refer to need not exist.
extern "C" { fn putchar(c: i32) -> i32; fn nowhere_to_be_found(x: i32) -> i32; static NOWHERE: i64; static opterr: i32; fn abs(x: i32) -> i32; fn labs(x: i64) -> i64; }
fn never() -> i64 { unsafe { nowhere_to_be_found(1); NOWHERE } }
fn neither<T>(_: T) -> i64 { never() }
#[no_mangle] pub extern "C" fn exported() -> i64 { neither(3) + never() }
static TABLE: [fn(i32) -> i32; 2] = [|x| unsafe { abs(x) }, by_table]; fn by_table(x: i32) -> i32 { inner::<i64>(x) } fn inner<T>(x: i32) -> i32 { unsafe { labs(x as i64) as i32 + 1 } }
fn main() { unsafe { putchar(48 + TABLE[0](-3)); putchar(48 + TABLE[1](-4)); putchar(48 + opterr); } }

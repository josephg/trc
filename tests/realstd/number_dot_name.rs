// A `.` behind a number is not of it if a name follows, of whatever letters. Found by lexfuzz.
macro_rules! count { ($($t:tt)*) => { 0 $(+ { let _ = stringify!($t); 1 })* } }
trait É { fn é(self) -> i32; }
impl É for i32 { fn é(self) -> i32 { self + 1 } }
fn main() {
    println!("{} {} {} {} {}", count!(1.é), count!(0o1.é), count!(0x1f.é), count!(0b1.é()), count!(1.5.é));
    println!("{} {} {}", 1.é(), 0o17.é(), 0x1_0.é());
}

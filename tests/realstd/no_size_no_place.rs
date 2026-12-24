// A constant without a size is at the address that is its alignment, as an empty `Vec` is; a static has a place of its own.
#[repr(align(4))]
struct Four;
#[derive(Debug)]
#[repr(align(65536))]
struct Wide;
static FOUR: Four = Four;
trait Name { fn name(&self) -> usize; }
impl Name for Wide { fn name(&self) -> usize { self as *const Self as usize } }
const BEHIND: *const () = (&() as *const ()).wrapping_byte_add(2);
const BEFORE: *const () = (&Four as *const Four as *const ()).wrapping_byte_add(usize::MAX);
const OBJECT: &dyn Name = &Wide;
static LIST: [&[u64]; 3] = [&[], &[7], &[]];
static PAIR: (&Wide, u8, &'static str) = (&Wide, 5, "");
fn at<T>(x: &T) -> usize { x as *const T as usize }
fn of<T: 'static>() -> usize { let x: &'static [T; 0] = &[]; at(x) }
fn main() {
    println!("{} {} {}", at::<()>(&()), at::<Four>(const { &Four }), at::<Wide>(const { &Wide }));
    println!("{} {} {}", BEHIND as usize, BEFORE as usize, OBJECT.name());
    println!("{} {} {}", of::<u8>(), of::<u64>(), of::<Wide>());
    println!("{} {} {:?}", LIST[0].as_ptr() as usize, LIST[2].as_ptr() as usize, LIST);
    println!("{} {:?}", at(PAIR.0), PAIR);
    println!("{} {}", Vec::<i32>::new().as_ptr() == <&[i32]>::default().as_ptr(), <Box<[i32]>>::default().as_ptr() == (&[]).as_ptr());
    println!("{}", at(&FOUR) != 4 && at(&FOUR) % 4 == 0);
}

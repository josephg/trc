// The address of a constant without size is its alignment; of others it is somewhere, and may be used with any distance, also a negative one.
#[repr(align(4))] struct Four;
#[repr(align(64))] struct Large;
#[repr(align(4096))] struct Page;
static X: [u32; 4] = [1, 2, 3, 4];
static FOUR: Four = Four;
struct P(*const u32); unsafe impl Sync for P {}
static BEFORE: P = P((&raw const X as *const u32).wrapping_sub(3));
const BEHIND: *const u32 = (&raw const X as *const u32).wrapping_add(6);
static BOTH: [P; 2] = [P(BEHIND.wrapping_sub(5)), P(BEHIND.wrapping_sub(40))];
const A: *const () = (&() as *const ()).wrapping_byte_add(2);
const B: *const () = (&Four as *const _ as *const ()).wrapping_byte_add(usize::MAX);
const C: *const () = (&Four as *const _ as *const ()).wrapping_byte_add(2);
static ALL: (&(), &Four, &[u64; 0], Option<&Large>, &[u32], &str) = (&(), &Four, &[], Some(&Large), &[], "");
#[inline(never)] fn at<T: ?Sized>(x: &T) -> usize { x as *const T as *const u8 as usize }
fn main() {
    let x = &raw const X as usize;
    println!("{} {}", x.wrapping_sub(BEFORE.0 as usize), (BEHIND as usize).wrapping_sub(x));
    println!("{} {}", (BOTH[0].0 as usize).wrapping_sub(x), x.wrapping_sub(BOTH[1].0 as usize));
    println!("{}", unsafe { *BEFORE.0.add(4) });
    println!("{} {} {}", A.addr(), B.addr(), C.addr());
    println!("{} {} {} {}", at(&()), at(&Four), at(&Large), at(&Page) % 4096);
    println!("{} {} {} {} {}", at(ALL.0), at(ALL.1), at(ALL.2), at(ALL.3.unwrap()), at(ALL.4));
    println!("{} {}", at(&FOUR) == 4, <&[i32]>::default().as_ptr() == <Vec<i32>>::new().as_ptr());
}

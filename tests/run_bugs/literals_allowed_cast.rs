// A literal takes the type that it is cast to, also where it may be out of range.
#![allow(overflowing_literals)]
fn main() {
    assert_eq!(0xfedc_ba98_7654_3217 as u64, 0xfedc_ba98_7654_3217u64);
    assert_eq!((0xfedc_ba98_7654_3217 as u64).wrapping_mul(16), 0xedcb_a987_6543_2170u64);
    assert_eq!(-0x1_0000_0001 as i64, -4294967297i64);
    assert_eq!(!0x1_0000_0001 as u64, 0xffff_fffe_ffff_fffeu64);
    assert_eq!((200 as i8, 0x1ff as u8, 3_000_000_000 as usize), (-56, 255, 3_000_000_000usize));
    let x = 0x1_0000_0001;
    assert_eq!(x as u64, 1);
}

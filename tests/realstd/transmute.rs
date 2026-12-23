#![feature(transmutability, adt_const_params)]
use std::mem::{Assume, TransmuteFrom, MaybeUninit};
fn yes<D: TransmuteFrom<S, A>, S, const A: Assume>() {}
#[repr(C)] struct P(u8, u16);
fn main() {
    yes::<u32, [u8; 4], { Assume::NOTHING }>(); yes::<u8, bool, { Assume::NOTHING }>(); yes::<bool, u8, { Assume::VALIDITY }>(); yes::<u32, char, { Assume::NOTHING }>();
    yes::<&MaybeUninit<u32>, &MaybeUninit<i32>, { Assume::SAFETY }>(); yes::<&[u8; 4], &u32, { Assume::NOTHING }>(); yes::<[u8; 2], u32, { Assume::NOTHING }>();
    yes::<MaybeUninit<u32>, P, { Assume::SAFETY }>(); yes::<Option<bool>, u8, { Assume { safety: true, validity: true, ..Assume::NOTHING } }>(); yes::<u8, Option<bool>, { Assume::NOTHING }>();
    let x: [u8; 4] = unsafe { TransmuteFrom::<u32, { Assume::NOTHING }>::transmute(0x01020304u32) }; println!("{x:?}");
}

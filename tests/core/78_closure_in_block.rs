fn main() {
    let a = Some(3u8).map(unsafe { |x| x.wrapping_add(1) }); println!("{a:?}");
    let a = Some(3u8).map({ |x| x.wrapping_add(1) }); println!("{a:?}");
    let a = Some(3u8).map({ let k = 2; move |x| x.wrapping_add(k) }); println!("{a:?}");
    let a = Some(3u8).map(if a.is_some() { |x: u8| x.wrapping_add(1) } else { |x: u8| x }); println!("{a:?}");
    let mut b = Box::new(std::mem::MaybeUninit::<u32>::uninit()); unsafe { b.as_mut_ptr().write(7); println!("{}", b.assume_init_read()); println!("{}", *b.as_ptr()); }
}

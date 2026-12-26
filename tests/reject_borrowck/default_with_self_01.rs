// lifetime
pub trait Fs<'a, T, G = &'a Self> { type Sl; } struct Vi<'b, T>(&'b mut [T]);
impl<'a, 'b, T> Fs<'a, &'b mut T> for Vi<'b, T> { type Sl = &'b mut [T]; } trait Ma { type It; type Fa: for<'a> Fs<'a, Self::It>; fn nx<'a>(s: &mut <Self::Fa as Fs<'a, Self::It>>::Sl) -> &'static mut u8; } impl<'b> Ma for Vi<'b, u8> { type It = &'b mut u8; type Fa = Vi<'b, u8>; fn nx<'a>(s: &mut <Self::Fa as Fs<'a, Self::It>>::Sl) -> &'static mut u8 { let (h, t) = std::mem::take(s).split_first_mut().unwrap(); *s = t; h } } //~ ERROR
fn main() {}

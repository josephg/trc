mod part1 {
pub trait Fs<'a, T, G = &'a Self> { type Sl; } struct Vi<'b, T>(&'b mut [T]);
impl<'a, 'b, T> Fs<'a, &'b mut T> for Vi<'b, T> { type Sl = &'a mut [T]; } trait Ma { type It; type Fa: for<'a> Fs<'a, Self::It>; fn nx<'a>(s: &mut <Self::Fa as Fs<'a, Self::It>>::Sl, r: &'a u8) -> &'a u8; } impl<'b, T> Ma for Vi<'b, T> { type It = &'b mut T; type Fa = Vi<'b, T>; fn nx<'a>(s: &mut <Self::Fa as Fs<'a, Self::It>>::Sl, r: &'a u8) -> &'a u8 { let _n = s.len(); r } }
}
mod part2 {
pub trait Fs<'a, T, G = &'a Self> { type Sl; } struct Vi<'b, T>(&'b mut [T]);
impl<'a, 'b, T> Fs<'a, &'b mut T> for Vi<'b, T> { type Sl = &'a mut [T]; } trait Ma { type It; type Fa: for<'a> Fs<'a, Self::It>; fn nx<'a>(s: &mut <Self::Fa as Fs<'a, Self::It>>::Sl, r: &'a u8) -> &'a u8; } impl<'b, T> Ma for Vi<'b, T> { type It = &'b mut T; type Fa = Vi<'b, T>; fn nx<'a>(s: &mut <Self::Fa as Fs<'a, Self::It>>::Sl, r: &'a u8) -> &'a u8 { *s = std::mem::take(s); r } }
}
mod part3 {
pub trait Fs<'a, T, G = &'a Self> { type Sl; } struct Vi<'b, T>(&'b mut [T]);
impl<'a, 'b, T> Fs<'a, &'b mut T> for Vi<'b, T> { type Sl = &'a mut [T]; } fn nx<'a, 'b, T>(s: &mut <Vi<'b, T> as Fs<'a, &'b mut T>>::Sl, r: &'a u8) -> &'a u8 { *s = std::mem::take(s); r }
}
mod part4 {
pub trait Fs<'a, T, G = &'a Self> { type Sl; } struct Vi<'b, T>(&'b mut [T]);
impl<'a, 'b, T> Fs<'a, &'b mut T> for Vi<'b, T> { type Sl = &'b mut [T]; } trait Ma { type It; type Fa: for<'a> Fs<'a, Self::It>; fn nx<'a>(s: &mut <Self::Fa as Fs<'a, Self::It>>::Sl) -> Self::It; } impl<'b, T> Ma for Vi<'b, T> { type It = &'b mut T; type Fa = Vi<'b, T>; fn nx<'a>(s: &mut <Self::Fa as Fs<'a, Self::It>>::Sl) -> Self::It { let (h, t) = std::mem::take(s).split_first_mut().unwrap(); *s = t; h } }
}
fn main() {}

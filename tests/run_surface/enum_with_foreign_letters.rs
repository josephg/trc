// Names with letters that are not of ASCII, in what a derive writes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
enum Wörter { #[default] Äöß, בחג(u8), Ｘ { größe: u16 } }
#[derive(Debug, Clone, Copy, PartialEq)] struct Größe { höhe: u8 }
fn main() { let w = Wörter::Ｘ { größe: 3 }; println!("{:?} {:?} {:?} {}", w.clone(), Wörter::default(), Größe { höhe: 1 }, Wörter::בחג(1) < w); }

// A `const fn` may take apart a value whose parts are `Copy` by the bounds, though the type itself is not.
struct Disp<'a, F, T: ?Sized>(&'a T, F); struct Combo<'a, F, B, T: ?Sized>(&'a T, F, B);
impl<'a, F: Copy, T: ?Sized> Disp<'a, F, T> {
    const fn on<B: Copy>(self, bg: B) -> Combo<'a, F, B, T> { let Self(inner, fg) = self; Combo(inner, fg, bg) }
    const fn with<G: Copy>(self, g: G) -> Disp<'a, G, T> { let Self(inner, _) = self; Disp(inner, g) }
    const fn both(self, _x: ([F; 2], Option<F>)) -> &'a T { self.0 }
}
const C: Combo<'static, u8, i64, str> = Disp("x", 2u8).on(3i64);
fn main() { println!("{} {} {}", C.0, C.1, C.2); println!("{} {}", Disp(&1, 2).with('c').1, Disp(&5, 1).both(([1, 2], None))); }

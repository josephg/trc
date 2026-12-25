// E0505
// The result of a method is an alias whose argument has a lifetime.
struct Part<'a, T>(&'a T);
type Maybe<T> = Result<T, Vec<T>>;
struct Whole<T>(T);
impl<T> Whole<T> {
    fn part(&self) -> Maybe<Part<'_, T>> { Ok(Part(&self.0)) }
}
fn main() {
    let w = Whole(String::from("w"));
    let p = w.part();
    drop(w); //~ ERROR
    println!("{}", p.ok().unwrap().0);
}

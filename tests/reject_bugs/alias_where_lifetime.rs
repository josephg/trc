// What is behind `where` is read for an alias that has only lifetimes, too.
type Fits<'a> where &'a u8: Copy = &'a u8;
type Broken<'a> where 'a (): Copy = &'a u8; //~ ERROR

fn main() {
    let _: Fits = &1;
}

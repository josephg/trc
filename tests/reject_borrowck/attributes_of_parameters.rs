// E0505
// Attributes may stand before the parameters, those of the library too. That of `B` is the second one.
struct Two<#[cfg(all())] 'a, #[cfg(any())] 'gone, #[allow(unused)] 'b, #[allow(unused)] T: 'b>(&'a T, &'b T);
fn second<#[allow(unused)] 'a, #[allow(unused)] 'b: 'a>(t: &Two<'a, 'b, String>) -> &'b str { t.1 }
fn main() {
    let (a, b) = (String::from("a"), String::from("b"));
    let r = {
        let t = Two(&a, &b);
        second(&t)
    };
    drop(a);
    drop(b); //~ ERROR
    println!("{r}");
}

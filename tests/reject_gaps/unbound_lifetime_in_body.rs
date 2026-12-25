fn main() {
    let _fine: Box<dyn for<'c> Fn(&'c u8) -> &'c u8> = Box::new(|x| x);
    let _f: Option<Box<dyn for<'c> Fn() -> &'c u8>> = None; //~ ERROR
}

fn main() {
    let o = Some(1);
    if let Some(x) = o && x > 0 {} //~ ERROR
    while o.is_some() && let Some(_x) = o {} //~ ERROR
}

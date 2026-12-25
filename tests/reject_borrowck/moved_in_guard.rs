// E0382: a guard moves what the arms behind it test.
fn main() {
    let b = &mut true;
    match b { //~ ERROR
        &mut false => {}
        _ if { (|| { let bar = b; *bar = false; })(); false } => {} //~ ERROR
        &mut true => {} //~ ERROR
        _ => {}
    }
}

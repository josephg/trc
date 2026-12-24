fn main() {
    let x = -5;
    let _y = x < -1;
    if x<-1 { } //~ ERROR unexpected token: `<-`
}

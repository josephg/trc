fn f(x: i32) -> bool {
    x<-1 //~ ERROR
}

fn main() {
    f(1);
}

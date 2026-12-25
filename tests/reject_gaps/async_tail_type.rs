async fn a() {}
async fn f() -> Result<(), i32> {
    let _x = 1;
    a().await //~ ERROR
}

fn main() {}

struct Guard {
    name: String,
}

impl Drop for Guard {
    fn drop(&mut self) {}
}

fn main() {
    let guard = Guard { name: String::new() };
    match (Some(1), 2) {
        (Some(x), 2) => {}
        _ => {}
    }
    match guard { //~ ERROR
        Guard { name } => {}
    }
}

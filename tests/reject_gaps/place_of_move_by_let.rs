fn take(list: &Option<String>) {
    if let Some(1) = Some(1) {}
    let Some(name) =
        *list //~ ERROR
    else {
        return;
    };
}

fn main() {}

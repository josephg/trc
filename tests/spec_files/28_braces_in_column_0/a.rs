pub mod i {
pub fn n() -> i64 {
let mut s = 0;
for i in 0..3 {
{
s += i;
}
}
s
}
}
/*
}
*/
pub struct S {
pub x: i64
}
pub fn n() -> i64 {
let s = S {
x: 5
};
let t = "
}
";
match s {
S {
x
} => {
x + t.len() as i64
}
}
}

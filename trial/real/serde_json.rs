use serde_json::{Map, Value, Number};
fn main() {
    let t = r#" {"a": [1, -2.5, 1e30, true, null, "x\u00e9\n\ud83d\ude00"], "b": {"c": {}, "d": [[], [[]]]}, "n": 18446744073709551615, "z": -9223372036854775808, "f": 0.1} "#;
    let v: Value = serde_json::from_str(t).unwrap(); println!("{v}"); println!("{}", serde_json::to_string_pretty(&v).unwrap()); println!("{:?}", v);
    println!("{} {:?} {:?} {:?}", v["a"][1], v["n"].as_u64(), v["z"].as_i64(), v.pointer("/b/d/1/0")); println!("{}", v["a"][5].as_str().unwrap());
    for bad in ["{", "[1,]", "tru", "\"\\q\"", "1 2", "{\"a\" 1}", "[1e999]", "\"\u{1}\""] { println!("{}", serde_json::from_str::<Value>(bad).unwrap_err()) }
    let mut m = Map::new(); m.insert("k".into(), Value::from(vec![1u8, 2])); m.insert("e".into(), Value::Number(Number::from_f64(1.5e-7).unwrap())); println!("{}", Value::Object(m.clone())); println!("{:?}", m.remove("k"));
    println!("{:?}", serde_json::from_slice::<Vec<Vec<u16>>>(b"[[1,2],[],[65535]]")); println!("{:?}", serde_json::from_str::<(i8, String, Option<bool>)>("[-5, \"q\", null]")); println!("{:?}", serde_json::from_str::<Vec<u8>>("[256]").map_err(|e| (e.line(), e.column(), e.to_string())));
    println!("{}", serde_json::to_string(&std::collections::BTreeMap::from([(3, "x"), (1, "\"\\\t\u{8}")])).unwrap()); println!("{}", v == serde_json::from_str::<Value>(&v.to_string()).unwrap());
}

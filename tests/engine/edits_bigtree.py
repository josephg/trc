EDITS=[
 ('body in the program','bigtree','src/main.rs','fn main() {','fn main() { println!("{}", 6 * 7);'),
 ('a new line at the top of the program','bigtree','src/main.rs','mod serve;','\nmod serve;'),
 ('body in a low crate','bytes','src/bytes_mut.rs','1 << (repr + (MIN_ORIGINAL_CAPACITY_WIDTH - 1))','(1 << (repr + (MIN_ORIGINAL_CAPACITY_WIDTH - 1))) + 0'),
 ('a comment in a low crate','bytes','src/bytes_mut.rs','fn original_capacity_from_repr','// more\nfn original_capacity_from_repr'),
 ('fields of a struct change places','http','src/uri/mod.rs','    scheme: Scheme,\n','    pub(crate) unused_: u8,\n    scheme: Scheme,\n'),
 ('a type error in a body','http','src/status.rs','as_u16(&self) -> u16 {\n','as_u16(&self) -> u16 {\n        let _x: u8 = "no";\n'),
 ('a new fn nobody calls','http','src/status.rs','impl StatusCode {\n','impl StatusCode {\n    pub fn new_one(&self) -> u32 { 7 }\n'),
]
EDITS+=[
 ('lines move above a panic, in a low crate','bytes','src/bytes.rs','impl Bytes {','\n\n\nimpl Bytes {'),
 ('a borrow error in a body','bytes','src/bytes_mut.rs','    if repr == 0 {','    let s = String::new(); let t = s; let u = s;\n    if repr == 0 {'),
 ('a generic body that is taken in elsewhere','itoa','src/lib.rs','pub fn new() -> Buffer {','pub fn new() -> Buffer {\n        let _more = 1 + 1;'),
 ('what is printed','serde_json','src/ser.rs','fn write_null<W>(&mut self, writer: &mut W) -> io::Result<()>\n    where\n        W: ?Sized + io::Write,\n    {\n        writer.write_all(b"null")','fn write_null<W>(&mut self, writer: &mut W) -> io::Result<()>\n    where\n        W: ?Sized + io::Write,\n    {\n        writer.write_all(b"NULL")'),
]
EDITS+=[
 ('body of a const fn that nobody has run','http','src/status.rs','as_u16(&self) -> u16 {\n','as_u16(&self) -> u16 {\n        let _more = 1 + 1;\n'),
 ('no constant can call what a const fn calls','http','src/status.rs','as_u16(&self) -> u16 {\n','as_u16(&self) -> u16 {\n        let _s = String::from("no");\n'),
 ('body of a const fn whose value is in a table','http','src/uri/path.rs','const fn build_path_map() -> [u8; 256] {\n','const fn build_path_map() -> [u8; 256] {\n    if true { return [1; 256]; }\n'),
]
# Fns that come, go or change: core/src/items.rs.
EDITS+=[
 ('another signature, that means the same','http','src/status.rs','pub fn canonical_reason(&self) -> Option<&\'static str> {','pub fn canonical_reason<\'a>(&\'a self) -> Option<&\'static str> {'),
 ('a type that is not there in a new signature','http','src/status.rs','impl StatusCode {\n','impl StatusCode {\n    pub fn new_one(&self) -> Nothing { 7 }\n'),
 ('a new fn, and an old one that calls it','http','src/status.rs','pub fn is_success(&self) -> bool {\n','fn new_one(&self) -> bool { self.0.get() == 299 }\n    pub fn is_success(&self) -> bool {\n        if self.new_one() { return false; }\n'),
 ('the same name twice','http','src/status.rs','impl StatusCode {\n','impl StatusCode {\n    pub fn is_success(&self) -> u32 { 7 }\n'),
 ('a method has another name now, which others call','http','src/status.rs','pub fn canonical_reason(&self)','pub fn canonical_cause(&self)'),
 ('a new method goes before that of a trait','http','src/status.rs','impl StatusCode {\n','impl StatusCode {\n    pub fn to_string(&self) -> String { String::from("status") }\n    pub fn clone(&self) -> StatusCode { *self }\n'),
 ('a new generic fn, with a body that is wrong','http','src/status.rs','impl StatusCode {\n','impl StatusCode {\n    pub fn new_one<T: Clone>(&self, t: &T) -> (T, T) { (t.clone(), t) }\n'),
]

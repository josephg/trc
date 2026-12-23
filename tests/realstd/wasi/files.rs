// Files, folders, errors, the environment and time through WASI. Run with a folder `/d` that is empty.
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};
use std::path::Path;
fn e<T>(w: &str, r: io::Result<T>) { match r { Ok(_) => println!("{w}: ok"), Err(e) => println!("{w}: {:?} {:?} {e}", e.kind(), e.raw_os_error()) } }
fn main() {
    for n in 0..85 { println!("{n} {} {:?}", io::Error::from_raw_os_error(n), io::Error::from_raw_os_error(n).kind()); }
    println!("{:?}", std::env::args().skip(1).collect::<Vec<_>>());
    println!("{:?} {:?}", std::env::var("A"), std::env::var("NOT"));
    let mut v: Vec<_> = std::env::vars().collect(); v.sort(); println!("{v:?}");
    unsafe { std::env::set_var("B", "x=y"); std::env::set_var("A", "new"); std::env::remove_var("NOT"); }
    println!("{:?} {:?}", std::env::var("A"), std::env::var("B"));
    unsafe { std::env::remove_var("A"); } println!("{:?}", std::env::var("A"));
    println!("{:?}", std::env::current_dir());
    e("open none", File::open("/d/none"));
    e("open outside", File::open("/nowhere/x"));
    e("write", fs::write("/d/a", "hello\nworld\n"));
    println!("{:?}", fs::read_to_string("/d/a"));
    e("new", OpenOptions::new().write(true).create_new(true).open("/d/a"));
    let mut f = OpenOptions::new().read(true).append(true).open("/d/a").unwrap();
    f.write_all(b"more").unwrap(); f.seek(SeekFrom::Start(6)).unwrap();
    let mut s = String::new(); f.read_to_string(&mut s).unwrap(); println!("{s:?} {:?}", f.stream_position());
    e("set_len", f.set_len(3)); println!("{:?} {:?}", f.metadata().unwrap().len(), f.seek(SeekFrom::End(-1)));
    e("seek", f.seek(SeekFrom::End(-10))); e("sync", f.sync_all());
    e("read only", File::open("/d/a").unwrap().write_all(b"x"));
    drop(f);
    e("mkdir", fs::create_dir("/d/dir")); e("mkdir again", fs::create_dir("/d/dir")); e("mkdir all", fs::create_dir_all("/d/dir/x/y/z"));
    e("rmdir full", fs::remove_dir("/d/dir")); e("unlink dir", fs::remove_file("/d/dir")); e("rmdir file", fs::remove_dir("/d/a"));
    for i in 0..300 { fs::write(format!("/d/dir/file with a longer name {i}"), vec![b'x'; i]).unwrap(); }
    let mut l: Vec<_> = fs::read_dir("/d/dir").unwrap().map(|x| { let x = x.unwrap(); (x.file_name(), x.path(), x.file_type().unwrap().is_dir(), x.metadata().unwrap().len() * !x.file_type().unwrap().is_dir() as u64) }).collect();
    l.sort(); println!("{} {:?} {:?}", l.len(), l[0], l[300]);
    e("readdir none", fs::read_dir("/d/none")); e("readdir file", fs::read_dir("/d/a"));
    e("rename", fs::rename("/d/a", "/d/dir/b")); e("rename none", fs::rename("/d/a", "/d/c"));
    e("copy", fs::copy("/d/dir/b", "/d/c")); println!("{:?}", fs::read("/d/c"));
    e("hard_link", fs::hard_link("/d/c", "/d/hard")); println!("{:?}", fs::read("/d/hard"));
    #[allow(deprecated)] e("soft_link", fs::soft_link("c", "/d/soft"));
    println!("{:?} {:?}", fs::read_link("/d/soft"), fs::read("/d/soft")); e("readlink file", fs::read_link("/d/c"));
    println!("{:?} {:?}", fs::symlink_metadata("/d/soft").map(|m| m.file_type().is_symlink()), fs::metadata("/d/soft").map(|m| m.is_file()));
    for p in ["/d/dir/../c", "/d/./dir//x/y/../..", "/d/soft", "/d/none", "/d", "d/c", "."] { println!("{p} {:?} {}", fs::canonicalize(p), Path::new(p).exists()); }
    e("chdir", std::env::set_current_dir("/d/dir")); println!("{:?} {:?}", std::env::current_dir(), fs::read("b"));
    println!("{:?}", fs::read("../c")); e("chdir none", std::env::set_current_dir("/d/none")); e("chdir file", std::env::set_current_dir("/d/c"));
    e("chdir up", std::env::set_current_dir("..")); println!("{:?}", std::env::current_dir()); e("chdir root", std::env::set_current_dir("/d"));
    println!("{:?}", fs::metadata("/d/c").and_then(|m| m.modified()).map(|t| t.elapsed().unwrap().as_secs() < 100));
    e("nul", File::open("a\0b")); e("empty", File::open(""));
    e("perm", fs::metadata("/d/c").map(|m| m.permissions().readonly()));
    e("remove all", fs::remove_dir_all("/d/dir")); println!("{}", Path::new("/d/dir").exists());
    e("rm", fs::remove_file("/d/c")); e("rm again", fs::remove_file("/d/c")); e("rm", fs::remove_file("/d/hard")); e("rm", fs::remove_file("/d/soft"));
    println!("{}", fs::read_dir("/d").unwrap().count());
    let mut l = String::new(); println!("{:?} {l:?}", io::stdin().lock().read_line(&mut l)); println!("{:?}", io::stdin().lines().map(|l| l.unwrap()).collect::<Vec<_>>());
    let t = std::time::Instant::now(); std::thread::sleep(std::time::Duration::from_millis(20)); println!("{}", t.elapsed().as_millis() >= 20);
    println!("{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() > 1_700_000_000);
    e("spawn", std::thread::Builder::new().spawn(|| ())); e("command", std::process::Command::new("ls").spawn());
    print!("no line end"); io::stderr().write_all(b"err\n").unwrap();
    std::process::exit(7)
}

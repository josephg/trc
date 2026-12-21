// Machine cost floor. rustc -O -C target-cpu=native costs.rs
use std::{arch::aarch64::*, arch::asm, ffi::c_void, time::Instant, hint::black_box, fs, io::Write};
extern "C" { fn mmap(a:*mut c_void,l:usize,p:i32,f:i32,fd:i32,o:i64)->*mut c_void; fn munmap(a:*mut c_void,l:usize)->i32; }
fn best<R>(name:&str, per:f64, unit:&str, n:usize, mut f: impl FnMut()->R){ let mut b=f64::MAX; for _ in 0..n{let t=Instant::now(); black_box(f()); b=b.min(t.elapsed().as_secs_f64());} println!("{name:42} {:9.3} ms   {:8.3} {unit}", b*1e3, b*1e9/per); }
#[target_feature(enable="sha2")]
unsafe fn sha256_blocks(mut s0:uint32x4_t, mut s1:uint32x4_t, d:&[u8])->u32{
  static K:[u32;64]=[0x428a2f98;64]; // timing only
  for c in d.chunks_exact(64){ let (a0,a1)=(s0,s1);
    let mut m=[vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(c.as_ptr()))),vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(c.as_ptr().add(16)))),vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(c.as_ptr().add(32)))),vreinterpretq_u32_u8(vrev32q_u8(vld1q_u8(c.as_ptr().add(48))))];
    for r in 0..16{ let w=vaddq_u32(m[0],vld1q_u32(K.as_ptr().add(r*4))); let t=s0; s0=vsha256hq_u32(s0,s1,w); s1=vsha256h2q_u32(s1,t,w);
      let n=vsha256su1q_u32(vsha256su0q_u32(m[0],m[1]),m[2],m[3]); m=[m[1],m[2],m[3],n]; }
    s0=vaddq_u32(s0,a0); s1=vaddq_u32(s1,a1);} vaddvq_u32(veorq_u32(s0,s1)) }
fn main(){ unsafe{ asm!("nop");
  const M:usize=64<<20; let pages=M/16384;
  best("anon mmap, touch 64MB (1 thread)",pages as f64,"ns/16K page",8,||{let p=mmap(std::ptr::null_mut(),M,3,0x1002,-1,0) as *mut u8; for i in 0..pages{*p.add(i*16384)=1;} munmap(p as _,M)});
  best("anon mmap, touch 64MB (8 threads)",pages as f64,"ns/16K page",8,||{let p=mmap(std::ptr::null_mut(),M,3,0x1002,-1,0) as usize; std::thread::scope(|s|for t in 0..8{s.spawn(move||for i in 0..pages/8{*((p as *mut u8).add((t*pages/8+i)*16384))=1;});}); munmap(p as _,M)});
  let v=vec![1u8;M]; let mut w=vec![1u8;M];
  best("memcpy 64MB warm",M as f64,"ns/B",8,||{w.copy_from_slice(black_box(&v)); w[5]});
  let f=std::env::temp_dir().join("costs.bin"); fs::write(&f,&v).unwrap();
  best("fs::read 64MB (cached)",M as f64,"ns/B",8,||fs::read(&f).unwrap());
  best("read into warm buffer 64MB",M as f64,"ns/B",8,||{use std::io::Read; fs::File::open(&f).unwrap().read_exact(&mut w).unwrap()});
  best("mmap file, touch 64MB",M as f64,"ns/B",8,||{use std::os::fd::AsRawFd; let h=fs::File::open(&f).unwrap(); let p=mmap(std::ptr::null_mut(),M,1,2,h.as_raw_fd(),0) as *const u8; let mut s=0u64; for i in 0..pages{s+=*p.add(i*16384) as u64;} munmap(p as _,M); s});
  best("write 64MB new inode",M as f64,"ns/B",8,||{let _=fs::remove_file(&f); fs::File::create(&f).unwrap().write_all(&v).unwrap()});
  best("write 1MB new inode",(1<<20) as f64,"ns/B",20,||{let _=fs::remove_file(&f); fs::File::create(&f).unwrap().write_all(&v[..1<<20]).unwrap()});
  best("sha256 64MB (1 thread)",M as f64,"ns/B",5,||sha256_blocks(vdupq_n_u32(1),vdupq_n_u32(2),&v));
  best("spawn+join 8 threads",8.0,"ns/thread",50,||std::thread::scope(|s|for _ in 0..8{s.spawn(||());}));
  best("spawn+wait /usr/bin/true",1.0,"ns",30,||std::process::Command::new("/usr/bin/true").status().unwrap());
  let mut idx:Vec<u32>=(0..(M/64) as u32).collect(); let n=idx.len(); let mut r=88172645463325252u64; for i in (1..n).rev(){r^=r<<13;r^=r>>7;r^=r<<17; idx.swap(i,(r%(i as u64+1)) as usize);}
  best("random dependent-ish load 64MB",n as f64,"ns/load",5,||{let mut s=0u64; for &i in &idx{ s=s.wrapping_add(v[(i as usize*64)&(M-1)] as u64);} s});
  fs::remove_file(&f).ok(); } }

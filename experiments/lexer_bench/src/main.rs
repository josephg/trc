use std::arch::aarch64::*; use std::time::Instant; use std::hint::black_box; use std::collections::HashMap;
extern "C"{fn mmap(a:*mut u8,l:usize,p:i32,f:i32,fd:i32,o:i64)->*mut u8; fn munmap(a:*mut u8,l:usize)->i32;}
fn anon(l:usize)->*mut u8{unsafe{mmap(std::ptr::null_mut(),l,3,0x1002,-1,0)}}
fn best<F:FnMut()>(n:usize,mut f:F)->f64{let mut b=f64::MAX;for _ in 0..n{let t=Instant::now();f();b=b.min(t.elapsed().as_secs_f64());}b}
#[derive(Clone,Copy)] struct Tok{k:u8,s:u32,e:u32}
const ID:[u8;256]={let mut t=[0u8;256];let mut i=0;while i<256{let b=i as u8;if b.is_ascii_alphabetic()||b==b'_'||b>=128{t[i]=1}else if b.is_ascii_digit(){t[i]=2}i+=1}t};
// kinds:1 ident 2 num 3 str 4 char 5 lifetime 6 punct 7 comment(not emitted)
#[inline(never)] fn lex(s:&[u8],kinds:&mut Vec<u8>,starts:&mut Vec<u32>,mut idf:impl FnMut(usize,usize))->(usize,usize){ // s NUL-padded
 let n=s.len()-64; let mut i=0; let mut cb=0; let mut ws=0;
 loop{ if i>=n{break} let c=s[i]; let st=i;
  match c{
   b' '|b'\n'|b'\t'|b'\r'=>{i+=1; while matches!(s[i],b' '|b'\n'|b'\t'|b'\r'){i+=1} ws+=i-st; continue}
   0=>{if i>=n{break} i+=1;continue}
   b'/' if s[i+1]==b'/'=>{while i<n&&s[i]!=b'\n'{i+=1} cb+=i-st; continue}
   b'/' if s[i+1]==b'*'=>{let mut d=1;i+=2;while d>0&&i<n{if s[i]==b'/'&&s[i+1]==b'*'{d+=1;i+=2}else if s[i]==b'*'&&s[i+1]==b'/'{d-=1;i+=2}else{i+=1}} cb+=i-st; continue}
   b'"'=>{i=strl(s,i+1,n);kinds.push(3)}
   b'\''=>{ if s[i+1]==b'\\'{i+=3;while i<n&&s[i]!=b'\''{i+=1}i+=1;kinds.push(4)}
      else{ let l=match s[i+1]{0..=127=>1,128..=223=>2,224..=239=>3,_=>4}; if s[i+1+l]==b'\''{i+=2+l;kinds.push(4)} else{i+=1;while ID[s[i] as usize]!=0{i+=1}kinds.push(5)}}}
   b'0'..=b'9'=>{i+=1;loop{ if ID[s[i] as usize]!=0{i+=1}else if s[i]==b'.'&&s[i+1].is_ascii_digit(){i+=1}else{break}}kinds.push(2)}
   _ if ID[c as usize]!=0=>{ i+=1;while ID[s[i] as usize]!=0{i+=1}
      if i-st<=2&&(s[i]==b'"'||s[i]==b'#')&&(c==b'r'||c==b'b'||c==b'c'){ let raw=s[i-1]==b'r'; let mut h=0;let mut j=i;if raw{while s[j]==b'#'{h+=1;j+=1}}
         if s[j]==b'"'&&raw{ j+=1; loop{ if j>=n{break} if s[j]==b'"'{let mut q=0;while q<h&&s[j+1+q]==b'#'{q+=1} if q==h{j+=1+h;break}} j+=1} i=j; kinds.push(3);starts.push(st as u32);continue}
         else if s[i]==b'"'{i=strl(s,i+1,n);kinds.push(3);starts.push(st as u32);continue}}
      idf(st,i); kinds.push(1)}
   _=>{ i+=1; if (c==b':'&&s[i]==b':')||(c==b'-'&&s[i]==b'>')||(c==b'='&&(s[i]==b'>'||s[i]==b'='))||(c==b'&'&&s[i]==b'&')||(c==b'|'&&s[i]==b'|')||((c==b'!'||c==b'+'||c==b'-'||c==b'*'||c==b'<'||c==b'>')&&s[i]==b'='){i+=1} kinds.push(6)}
  } starts.push(st as u32);
 } (cb,ws)}
#[inline(always)] fn strl(s:&[u8],mut i:usize,n:usize)->usize{while i<n&&s[i]!=b'"'{if s[i]==b'\\'{i+=1}i+=1}i+1}
#[target_feature(enable="neon")] unsafe fn classify(s:&[u8],nl:&mut [u64],id:&mut [u64]){
 let w=vreinterpretq_u8_u64(vdupq_n_u64(0x8040201008040201)); let hi:[u8;16]=[0,0,0,2,4,9,4,8,0,0,0,0,0,0,0,0]; let lo:[u8;16]=[10,14,14,14,14,14,14,14,14,14,12,4,4,4,4,5];
 let h=vld1q_u8(hi.as_ptr());let l=vld1q_u8(lo.as_ptr());let n=vdupq_n_u8(b'\n');let f=vdupq_n_u8(15);
 for k in 0..s.len()/64{ let p=s.as_ptr().add(k*64); let v=[vld1q_u8(p),vld1q_u8(p.add(16)),vld1q_u8(p.add(32)),vld1q_u8(p.add(48))];
  let e=|x|vceqzq_u8(vandq_u8(vqtbl1q_u8(l,vandq_u8(x,f)),vqtbl1q_u8(h,vshrq_n_u8(x,4)))); let q=|a,b,c,d|vpaddq_u8(vpaddq_u8(vandq_u8(a,w),vandq_u8(b,w)),vpaddq_u8(vandq_u8(c,w),vandq_u8(d,w)));
  let a=q(vceqq_u8(v[0],n),vceqq_u8(v[1],n),vceqq_u8(v[2],n),vceqq_u8(v[3],n)); let b=q(e(v[0]),e(v[1]),e(v[2]),e(v[3])); let m=vreinterpretq_u64_u8(vpaddq_u8(a,b));
  *nl.get_unchecked_mut(k)=vgetq_lane_u64(m,0);*id.get_unchecked_mut(k)=vgetq_lane_u64(m,1);}}
#[inline(always)] fn h64(b:&[u8])->u64{ // overlapping-load mul-fold
 const K:u64=0x9E3779B97F4A7C15; let l=b.len(); unsafe{let p=b.as_ptr();
 let (a,c)= if l>=8{((p as *const u64).read_unaligned(),(p.add(l-8) as *const u64).read_unaligned())}else if l>=4{((p as *const u32).read_unaligned() as u64,(p.add(l-4) as *const u32).read_unaligned() as u64)}else{(*p as u64|(*p.add(l/2) as u64)<<8,*p.add(l-1) as u64)};
 let mut x=a^K^(l as u64); if l>16{let mut i=8;while i+8<l{x=(x.rotate_left(23)^(p.add(i) as *const u64).read_unaligned()).wrapping_mul(K);i+=8}}
 let r=(x as u128)*((c^0xA0761D6478BD642F) as u128); (r as u64)^((r>>64) as u64)}}
struct Intern{tab:Vec<(u32,u32)>,strs:Vec<(u32,u32)>,mask:usize}
impl Intern{fn new(c:usize)->Self{Intern{tab:vec![(0,0);c],strs:vec![(0,0)],mask:c-1}}
 #[inline(always)]fn add(&mut self,src:&[u8],s:usize,e:usize)->u32{let k=&src[s..e];let h=h64(k);let t=(h>>32) as u32;let mut i=h as usize&self.mask;loop{let (hh,id)=self.tab[i];if id==0{let id=self.strs.len() as u32;self.strs.push((s as u32,(e-s) as u32));self.tab[i]=(t,id);return id}
  if hh==t{let (a,l)=self.strs[id as usize];if l as usize==e-s&&&src[a as usize..(a+l) as usize]==k{return id}}i=(i+1)&self.mask}}}
fn walk(p:&std::path::Path,o:&mut Vec<std::path::PathBuf>){if let Ok(r)=std::fs::read_dir(p){for e in r.flatten(){let t=e.file_type().unwrap();if t.is_dir(){walk(&e.path(),o)}else if t.is_file()&&e.path().extension().map_or(false,|x|x=="rs"){o.push(e.path())}}}}
fn main(){
 // page faults
 for (mb,th) in [(256usize,1usize),(256,4),(256,8)]{ let l=mb<<20; let (mut a,mut b)=(f64::MAX,f64::MAX);
  for _ in 0..5{let p=anon(l) as usize; for pass in 0..2{let t=Instant::now(); std::thread::scope(|s|for i in 0..th{s.spawn(move||{let c=l/th;let mut o=i*c;while o<(i+1)*c{unsafe{((p+o) as *mut u8).write_volatile(1)};o+=16384}});}); let d=t.elapsed().as_secs_f64(); if pass==0{a=a.min(d)}else{b=b.min(d)}} unsafe{munmap(p as *mut u8,l)};}
  println!("fault {mb}MB {th}T: first-touch {:.0} ns/16K page wall ({:.2} GB/s), retouch {:.1} ns/page",a*1e9/(l/16384) as f64,l as f64/a/1e9,b*1e9/(l/16384) as f64);}
 // corpus
 let mut fs=vec![];for a in std::env::args().skip(1){walk(a.as_ref(),&mut fs)} fs.sort();
 let t=Instant::now(); let mut all=Vec::new();let mut nf=0;let mut sizes=vec![]; for f in &fs{ if all.len()>200<<20{break} if let Ok(d)=std::fs::read(f){ if d.len()>2<<20{continue} sizes.push(d.len()); all.extend_from_slice(&d);all.push(b'\n');nf+=1}}
 println!("read {nf} files {:.1}MB in {:.1} ms",all.len() as f64/1e6,t.elapsed().as_secs_f64()*1e3); sizes.sort();
 for th in [1usize,2,4,8]{ for mm in [false,true]{ let r=best(3,||{let nx=std::sync::atomic::AtomicUsize::new(0);std::thread::scope(|sc|for _ in 0..th{sc.spawn(||{let mut buf=vec![0u8;4<<20];loop{let i=nx.fetch_add(1,std::sync::atomic::Ordering::Relaxed);if i>=nf{break} use std::io::Read;use std::os::fd::AsRawFd;let mut f=std::fs::File::open(&fs[i]).unwrap();
   if mm{let l=f.metadata().unwrap().len() as usize;if l>0{unsafe{let p=mmap(std::ptr::null_mut(),l,1,2,f.as_raw_fd(),0);let mut o=0;while o<l{black_box(p.add(o).read_volatile());o+=16384}munmap(p,l);}}}else{loop{let n=f.read(&mut buf).unwrap();if n==0{break}}}}});});});
   println!("warm {} {th}T: {:.1} ms = {:.1} us/file",if mm{"open+fstat+mmap+touch+munmap"}else{"open+read into reused buf"},r*1e3,r*1e6/nf as f64);}}
 println!("file size median {} p90 {} ",sizes[nf/2],sizes[nf*9/10]);
 let bytes=all.len(); let mut lines=0;let mut blank=0;let mut com=0; for l in all.split(|&b|b==b'\n'){lines+=1;let t:&[u8]=l.trim_ascii();if t.is_empty(){blank+=1}else if t.starts_with(b"//"){com+=1}}
 all.extend_from_slice(&[0;64]);
 let kw:std::collections::HashSet<&str>="as break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while async await dyn".split(' ').collect();
 let mut k=Vec::new();let mut s=Vec::new(); let mut lens=[0usize;40];let mut kwn=0;let mut idb=0; let mut freq:HashMap<&[u8],u32>=HashMap::new();
 let a2=all.clone(); let (cb,ws)=lex(&all,&mut k,&mut s,|x,y|{let t=&a2[x..y]; if kw.contains(std::str::from_utf8(t).unwrap_or("")){kwn+=1}else{lens[(y-x).min(39)]+=1;idb+=y-x;*freq.entry(t).or_default()+=1}});
 let nt=k.len(); let c=|q|k.iter().filter(|&&x|x==q).count(); let idn=c(1)-kwn;
 println!("bytes {bytes} lines {lines} blank {:.1}% comment-lines {:.1}% bytes/line {:.1}",blank as f64*100./lines as f64,com as f64*100./lines as f64,bytes as f64/lines as f64);
 println!("tokens {nt} = {:.2}/line, {:.2} bytes/token; comment bytes {:.1}% ws bytes {:.1}%",nt as f64/lines as f64,bytes as f64/nt as f64,cb as f64*100./bytes as f64,ws as f64*100./bytes as f64);
 println!("ident {:.1}% kw {:.1}% punct {:.1}% num {:.1}% str {:.1}% char {:.2}% lifetime {:.2}%; uniq idents {} mean len {:.1}",idn as f64*100./nt as f64,kwn as f64*100./nt as f64,c(6) as f64*100./nt as f64,c(2) as f64*100./nt as f64,c(3) as f64*100./nt as f64,c(4) as f64*100./nt as f64,c(5) as f64*100./nt as f64,freq.len(),idb as f64/idn as f64);
 let cum=|m:usize|lens[..=m].iter().sum::<usize>() as f64*100./idn as f64; println!("ident len <=4 {:.0}% <=8 {:.0}% <=16 {:.0}% <=32 {:.0}%",cum(4),cum(8),cum(16),cum(32));
 let mut fv:Vec<u32>=freq.values().cloned().collect();fv.sort_by(|a,b|b.cmp(a)); let top=|m:usize|fv.iter().take(m).map(|&x|x as u64).sum::<u64>() as f64*100./idn as f64; println!("ident occurrences covered by top 256: {:.0}% top 4096: {:.0}%",top(256),top(4096)); drop(freq);
 // throughput
 let r=best(5,||{k.clear();s.clear();black_box(lex(&all,&mut k,&mut s,|_,_|{}));}); println!("scalar lex SoA: {:.2} GB/s {:.1} Mlines/s {:.2} ns/token",bytes as f64/r/1e9,lines as f64/r/1e6,r*1e9/nt as f64);
 let r=best(3,||{k.clear();s.clear();let mut it=Intern::new(1<<21);black_box(lex(&all,&mut k,&mut s,|x,y|{black_box(it.add(&all,x,y));}));}); println!("scalar lex + global intern (all idents+kw): {:.2} GB/s {:.1} Mlines/s {:.2} ns/token",bytes as f64/r/1e9,lines as f64/r/1e6,r*1e9/nt as f64);
 // per ~1MB chunk interner
 let r=best(3,||{let mut p=0;while p+(1<<20)+64<all.len(){k.clear();s.clear();let mut it=Intern::new(1<<16);black_box(lex(&all[p..p+(1<<20)+64],&mut k,&mut s,|x,y|{black_box(it.add(&all[p..],x,y));}));p+=1<<20;}}); println!("scalar lex + per-1MB intern: {:.2} GB/s {:.1} Mlines/s",bytes as f64/r/1e9,lines as f64/r/1e6);

 { let pr=&all; let r=best(3,||{let nx=std::sync::atomic::AtomicUsize::new(0);std::thread::scope(|sc|for _ in 0..8{sc.spawn(||{let mut k=Vec::with_capacity(1<<20);let mut s=Vec::with_capacity(1<<20);loop{let p=nx.fetch_add(1<<20,std::sync::atomic::Ordering::Relaxed);if p+(1<<20)+64>pr.len(){break}k.clear();s.clear();let mut it=Intern::new(1<<16);black_box(lex(&pr[p..p+(1<<20)+64],&mut k,&mut s,|x,y|{black_box(it.add(&pr[p..],x,y));}));}});});}); println!("8T scalar lex + per-1MB intern: {:.2} GB/s {:.1} Mlines/s",bytes as f64/r/1e9,lines as f64/r/1e6);}
 let mut nl=vec![0u64;bytes/64+1];let mut id=nl.clone(); let r=best(5,||unsafe{classify(&all[..bytes/64*64],&mut nl,&mut id);black_box(&nl);}); println!("NEON classify newline+ident-end bitmaps: {:.2} GB/s",bytes as f64/r/1e9);
 let small=&all[..1<<20]; let r=best(200,||unsafe{for _ in 0..1{classify(small,&mut nl,&mut id);black_box(&nl);}}); println!("  same, 1MB in cache: {:.2} GB/s",(1<<20) as f64/r/1e9);
 let mut dst=vec![0u8;bytes]; let r=best(5,||{dst.copy_from_slice(&all[..bytes]);black_box(&dst);}); println!("memcpy: {:.2} GB/s",bytes as f64/r/1e9);
 let _=std::mem::size_of::<Tok>(); let t=Tok{k:0,s:0,e:0};black_box((t.k,t.s,t.e));
}

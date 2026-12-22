#![allow(warnings)]
mod lex; mod util; use lex::*; use std::time::Instant; use std::arch::aarch64::*;
extern "C" { fn proc_pid_rusage(pid:i32,f:i32,b:*mut u64)->i32; }
fn ctr()->(u64,u64){ let mut b=[0u64;64]; unsafe{ proc_pid_rusage(std::process::id() as i32,4,b.as_mut_ptr()); } (b[2+29],b[2+30]) } // v4: instructions, cycles
#[inline(always)] fn mask(a:uint8x16_t,b:uint8x16_t,c:uint8x16_t,d:uint8x16_t)->u64{unsafe{ let bit=vreinterpretq_u8_u64(vdupq_n_u64(0x8040201008040201)); let s=vpaddq_u8(vpaddq_u8(vandq_u8(a,bit),vandq_u8(b,bit)),vpaddq_u8(vandq_u8(c,bit),vandq_u8(d,bit))); vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(s,s))) }}
/// id, start(before prev), op-char, newline
#[inline(always)] fn classify(p:*const u8)->(u64,u64,u64,u64){unsafe{
 const LO:[u8;16]=[5,7,7,7,7,7,7,7,7,7,6,2,2,2,2,10]; const HI:[u8;16]=[0,0,0,1,2,12,2,4,0,0,0,0,0,0,0,0];
 // operator characters that can glue: ! % & * + - . / 0x2x ; : < = > 0x3x ; ^ 0x5e ; | 0x7c
 const OL:[u8;16]=[0,1,0,0,0,1,1,0,0,0,1|2,1,2|8,1|2,1|2|4,1]; const OH:[u8;16]=[0,0,1,2,0,4,0,8,0,0,0,0,0,0,0,0];
 let v=vld1q_u8_x4(p); let (lo,hi,ol,oh,m)=(vld1q_u8(LO.as_ptr()),vld1q_u8(HI.as_ptr()),vld1q_u8(OL.as_ptr()),vld1q_u8(OH.as_ptr()),vdupq_n_u8(15));
 let id=|x|vtstq_u8(vqtbl1q_u8(lo,vandq_u8(x,m)),vqtbl1q_u8(hi,vshrq_n_u8::<4>(x))); let op=|x|vtstq_u8(vqtbl1q_u8(ol,vandq_u8(x,m)),vqtbl1q_u8(oh,vshrq_n_u8::<4>(x)));
 let ws=|x|vcleq_u8(vsubq_u8(x,vdupq_n_u8(1)),vdupq_n_u8(31)); let nl=|x|vceqq_u8(x,vdupq_n_u8(10));
 (mask(id(v.0),id(v.1),id(v.2),id(v.3)),mask(ws(v.0),ws(v.1),ws(v.2),ws(v.3)),mask(op(v.0),op(v.1),op(v.2),op(v.3)),mask(nl(v.0),nl(v.1),nl(v.2),nl(v.3))) }}
#[repr(C)] #[derive(Clone,Copy)] struct Sl{key:u64,tok:u32,_p:u32}
struct T{s:Vec<Sl>,mask:usize,next:u32}
impl T{ fn new(cap:usize)->T{ let mut t=T{s:vec![Sl{key:0,tok:0,_p:0};cap],mask:cap-1,next:0};
   for n in PRE.iter(){let mut b=[0u8;40];b[..n.len()].copy_from_slice(n.as_bytes());let k=key_of(&b,0,n.len());let id=t.next;t.next+=1;t.put(k,id<<6|(k::IDENT+(id<NKW)as u32));}
   for (c,kd) in [(b',',k::COMMA),(b';',k::SEMI),(b'#',k::HASH),(b'@',k::AT),(b'=',k::EQ),(b'!',k::BANG),(b'+',k::PLUS),(b'*',k::STAR),(b'%',k::PCT),(b'^',k::XOR),(b'&',k::AND),(b'|',k::OR),(b'-',k::MINUS),(b'<',k::LT),(b'>',k::GT),(b':',k::COLON),(b'.',k::DOT),(b'/',k::SLASH),(b'(',k::LP),(b')',k::RP),(b'{',k::LC),(b'}',k::RC),(b'[',k::LB),(b']',k::RB)]{t.put(c as u64,kd);} t }
 #[inline(always)] fn h(&self,k:u64)->usize{(k.wrapping_mul(0x9E3779B97F4A7C15)>>20) as usize&self.mask}
 fn put(&mut self,k:u64,tok:u32){let mut i=self.h(k);while self.s[i].key!=0{i=i+1&self.mask}self.s[i]=Sl{key:k,tok,_p:0};}
 #[inline(always)] fn get(&mut self,k:u64)->u32{let e=unsafe{self.s.get_unchecked(self.h(k))}; if e.key==k{e.tok}else{self.slow(k)}}
 #[cold] #[inline(never)] fn slow(&mut self,k:u64)->u32{let mut i=self.h(k);loop{let e=self.s[i];if e.key==k{return e.tok}if e.key==0{let id=self.next;self.next+=1;let t=id<<6|k::IDENT;self.s[i]=Sl{key:k,tok:t,_p:0};return t}i=i+1&self.mask}} }
static DEL:[(i8,u8);64]={let mut t=[(0i8,0u8);64];t[k::LP as usize]=(1,0);t[k::LB as usize]=(1,0);t[k::LC as usize]=(1,0);t[k::RP as usize]=(-1,1);t[k::RB as usize]=(-1,1);t[k::RC as usize]=(-1,1);t};
static SPEC:[bool;256]={let mut t=[false;256];let mut i=b'0';while i<=b'9'{t[i as usize]=true;i+=1}t[b'"' as usize]=true;t[b'\'' as usize]=true;t};
fn op2(a:u8,b:u8,c:u8)->(u32,usize){ match(a,b){(b'<',b'<')=>if c==b'='{(k::SHLEQ,3)}else{(k::SHL,2)},(b'>',b'>')=>if c==b'='{(k::SHREQ,3)}else{(k::SHR,2)},(b'.',b'.')=>if c==b'='{(k::DOT2EQ,3)}else{(k::DOT2,2)},
 (b':',b':')=>(k::PATH,2),(b'=',b'=')=>(k::EQEQ,2),(b'!',b'=')=>(k::NE,2),(b'<',b'=')=>(k::LE,2),(b'>',b'=')=>(k::GE,2),(b'&',b'&')=>(k::ANDAND,2),(b'|',b'|')=>(k::OROR,2),(b'-',b'>')=>(k::ARROW,2),(b'=',b'>')=>(k::FATARROW,2),
 (b'+',b'=')=>(k::ADDEQ,2),(b'-',b'=')=>(k::SUBEQ,2),(b'*',b'=')=>(k::MULEQ,2),(b'/',b'=')=>(k::DIVEQ,2),(b'%',b'=')=>(k::REMEQ,2),(b'^',b'=')=>(k::XOREQ,2),(b'&',b'=')=>(k::ANDEQ,2),(b'|',b'=')=>(k::OREQ,2),_=>(0,1)} }
fn uni(src:&[u8],end:usize,out:*mut u32,t:&mut T)->usize{ unsafe{
 const W:usize=64; let mut ids=[0u64;W+2]; let mut ops=[0u64;W+2]; let mut pos=[0u16;W*64+16]; let mut st=vec![0u32;4096]; let (mut sp,mut n)=(1usize,0usize); let p0=src.as_ptr(); let mut skip=0usize; let mut prev=0u64; let mut base=0; let mut bad=0u32;
 while base<end { let mut np=0usize; let mut pv=prev;
  for w in 0..W+1 { let (id,ws,op,_)=classify(p0.add((base+w*64).min(end+0)));*ids.get_unchecked_mut(w)=id;*ops.get_unchecked_mut(w)=op; if w==W{break}
   let mut s=!ws&!(id&(id<<1|pv)); pv=id>>63; let c=s.count_ones() as usize; let mut q=pos.as_mut_ptr().add(np); np+=c; let mut done=0; loop{ for _ in 0..8 {*q=(w*64) as u16+s.trailing_zeros() as u16;q=q.add(1);s&=s.wrapping_sub(1);} done+=8; if done>=c{break} } }
  prev=pv; let mut i=0;
  while i<np { let r=*pos.get_unchecked(i) as usize; i+=1; let s=base+r; if s<skip{continue} if s>=end{break}
   let c=*p0.add(s); let (w,o)=(r>>6,(r&63) as u32); let run=*ids.get_unchecked(w)>>o|(*ids.get_unchecked(w+1)<<1)<<(63-o); let len=((!run).trailing_zeros() as usize).max(1);
   let glue=(*ops.get_unchecked(w)>>o|(*ops.get_unchecked(w+1)<<1)<<(63-o))&3==3;
   if SPEC[c as usize]|glue|(len>8) {
     let g=|p:usize|*p0.add(p);
     if glue { if c==b'/'&&g(s+1)==b'/' { let mut e=s; while g(e)!=10&&e<end{e+=1} skip=e; continue }
       if c==b'/'&&g(s+1)==b'*' {let mut d=1;let mut e=s+2;while d>0{if g(e)==b'*'&&g(e+1)==b'/'{d-=1;e+=2}else if g(e)==b'/'&&g(e+1)==b'*'{d+=1;e+=2}else{e+=1}}skip=e;continue}
       let (kd,l)=op2(c,g(s+1),g(s+2)); if l>1{*out.add(n)=kd;n+=1;skip=s+l;continue} }
     else if len>8 && c>b'9' {*out.add(n)=t.get(key_of(src,s,len));n+=1;continue}
     else if c==b'"' {let mut e=s+1;while g(e)!=b'"'{e+=1+(g(e)==b'\\')as usize}e+=1;*out.add(n)=t.get(key_of(src,s,e-s)|1<<63)&!63|k::STR;n+=1;skip=e;continue}
     else if c==b'\'' { if (g(s+1)==b'_'||g(s+1).is_ascii_alphabetic())&&g(s+2)!=b'\'' {let mut e=s+1;while g(e)==b'_'||g(e).is_ascii_alphanumeric(){e+=1}*out.add(n)=t.get(key_of(src,s+1,e-s-1))&!63|k::LIFE;n+=1;skip=e;continue}
        let Ok((v,e))=char_lit(src,s+1)else{panic!()};*out.add(n)=v<<6|k::CHAR;n+=1;skip=e+1;continue}
     else { let mut v=0u64;let mut q=s;while g(q).is_ascii_digit(){v=v.wrapping_mul(10).wrapping_add((g(q)-b'0')as u64);q+=1} *out.add(n)=if q==s+len&&len<8{(v as u32)<<6|k::INT}else{t.get(key_of(src,s,len))&!63|k::INTBIG};n+=1;continue } }
   if c==b'b'&&len==1&&(*p0.add(s+1)==b'"'||*p0.add(s+1)==b'\''){ if *p0.add(s+1)==b'"'{let mut e=s+2;while *p0.add(e)!=b'"'{e+=1+(*p0.add(e)==b'\\')as usize}e+=1;*out.add(n)=t.get(key_of(src,s,e-s)|1<<63)&!63|k::BSTR;n+=1;skip=e;continue} let Ok((v,e))=char_lit(src,s+2)else{panic!()};*out.add(n)=v<<6|k::BYTE;n+=1;skip=e+1;continue}
   let key=(p0.add(s) as *const u64).read_unaligned()&(!0u64>>(64-8*len as u32)); let tk=t.get(key);
   let (d,cl)=DEL[(tk&63) as usize]; *out.add(n)=tk; sp-=cl as usize; let m=*st.get_unchecked(sp); let o=if cl!=0{m as usize}else{n}; *out.add(o)+=((n-o)as u32)<<6; *st.get_unchecked_mut(sp)=n as u32; sp+=(d>0)as usize; n+=1;
  } base+=W*64; }
 *out.add(n)=k::EOF; n }}
static MSK:[u64;17]={let mut m=[!0u64;17];let mut i=0;while i<8{m[i]=(1u64<<(8*i))-1;i+=1}m};static MSK2:[u64;17]={let mut m=[0u64;17];let mut i=9;while i<16{m[i]=(1u64<<(8*(i-8)))-1;i+=1}m[16]=!0;m};
fn uni2(src:&[u8],end:usize,out:*mut u32,t:&mut T)->usize{ unsafe{
 const W:usize=64; let mut ids=[0u64;W+2]; let mut ops=[0u64;W+2]; let mut pos=[0u16;W*64+16]; let mut st=vec![0u32;4096]; let (mut sp,mut n)=(1usize,0usize); let p0=src.as_ptr(); let mut skip=0usize; let mut prev=0u64; let mut base=0; let mut bad=0u32;
 while base<end { let mut np=0usize; let mut pv=prev;
  for w in 0..W+1 { let (id,ws,op,_)=classify(p0.add((base+w*64).min(end+0)));*ids.get_unchecked_mut(w)=id;*ops.get_unchecked_mut(w)=op; if w==W{break}
   let mut s=!ws&!(id&(id<<1|pv)); pv=id>>63; let c=s.count_ones() as usize; let mut q=pos.as_mut_ptr().add(np); np+=c; let mut done=0; loop{ for _ in 0..8 {*q=(w*64) as u16+s.trailing_zeros() as u16;q=q.add(1);s&=s.wrapping_sub(1);} done+=8; if done>=c{break} } }
  prev=pv; let mut i=0;
  while i<np { let r=*pos.get_unchecked(i) as usize; i+=1; let s=base+r; if s<skip{continue} if s>=end{break}
   let c=*p0.add(s); let (w,o)=(r>>6,(r&63) as u32); let run=*ids.get_unchecked(w)>>o|(*ids.get_unchecked(w+1)<<1)<<(63-o); let len=((!run).trailing_zeros() as usize).max(1);
   let glue=(*ops.get_unchecked(w)>>o|(*ops.get_unchecked(w+1)<<1)<<(63-o))&3==3;
   if SPEC[c as usize]|glue|(len>16) {
     let g=|p:usize|*p0.add(p);
     if glue { if c==b'/'&&g(s+1)==b'/' { let mut e=s; while g(e)!=10&&e<end{e+=1} skip=e; continue }
       if c==b'/'&&g(s+1)==b'*' {let mut d=1;let mut e=s+2;while d>0{if g(e)==b'*'&&g(e+1)==b'/'{d-=1;e+=2}else if g(e)==b'/'&&g(e+1)==b'*'{d+=1;e+=2}else{e+=1}}skip=e;continue}
       let (kd,l)=op2(c,g(s+1),g(s+2)); if l>1{*out.add(n)=kd;n+=1;skip=s+l;continue} }
     else if len>16 && c>b'9' {*out.add(n)=t.get(key_of(src,s,len));n+=1;continue}
     else if c==b'"' {let mut e=s+1;while g(e)!=b'"'{e+=1+(g(e)==b'\\')as usize}e+=1;*out.add(n)=t.get(key_of(src,s,e-s)|1<<63)&!63|k::STR;n+=1;skip=e;continue}
     else if c==b'\'' { if (g(s+1)==b'_'||g(s+1).is_ascii_alphabetic())&&g(s+2)!=b'\'' {let mut e=s+1;while g(e)==b'_'||g(e).is_ascii_alphanumeric(){e+=1}*out.add(n)=t.get(key_of(src,s+1,e-s-1))&!63|k::LIFE;n+=1;skip=e;continue}
        let Ok((v,e))=char_lit(src,s+1)else{panic!()};*out.add(n)=v<<6|k::CHAR;n+=1;skip=e+1;continue}
     else { let mut v=0u64;let mut q=s;while g(q).is_ascii_digit(){v=v.wrapping_mul(10).wrapping_add((g(q)-b'0')as u64);q+=1} *out.add(n)=if q==s+len&&len<8{(v as u32)<<6|k::INT}else{t.get(key_of(src,s,len))&!63|k::INTBIG};n+=1;continue } }
   if c==b'b'&&len==1&&(*p0.add(s+1)==b'"'||*p0.add(s+1)==b'\''){ if *p0.add(s+1)==b'"'{let mut e=s+2;while *p0.add(e)!=b'"'{e+=1+(*p0.add(e)==b'\\')as usize}e+=1;*out.add(n)=t.get(key_of(src,s,e-s)|1<<63)&!63|k::BSTR;n+=1;skip=e;continue} let Ok((v,e))=char_lit(src,s+2)else{panic!()};*out.add(n)=v<<6|k::BYTE;n+=1;skip=e+1;continue}
   let lo=(p0.add(s) as *const u64).read_unaligned()&*MSK.get_unchecked(len); let hi=(p0.add(s+8) as *const u64).read_unaligned()&*MSK2.get_unchecked(len); let key=lo^(hi.wrapping_mul(0xe7037ed1a0b428db)).rotate_left(29)|((len>8)as u64)<<63; let tk=t.get(key);
   let (d,cl)=DEL[(tk&63) as usize]; *out.add(n)=tk; sp-=cl as usize; let m=*st.get_unchecked(sp); let o=if cl!=0{m as usize}else{n}; *out.add(o)+=((n-o)as u32)<<6; *st.get_unchecked_mut(sp)=n as u32; sp+=(d>0)as usize; n+=1;
  } base+=W*64; }
 *out.add(n)=k::EOF; n }}
fn main(){ let a:Vec<String>=std::env::args().collect(); let mut src=std::fs::read(&a[1]).unwrap(); let len=src.len(); src.resize(len+8192,0);
 let o1=util::reserve(len*4+4096) as *mut u32; let o2=util::reserve(len*4+4096) as *mut u32; let mut bl=[f64::MAX;5]; let mut cy=[u64::MAX;5]; let mut ins=[u64::MAX;5]; let (mut n1,mut n2)=(0,0);
 for r in 0..9 { macro_rules! tm{($i:expr,$e:expr)=>{{let c0=ctr();let t=Instant::now();let r=$e;let d=t.elapsed().as_secs_f64()*1e3;let c1=ctr();if d<bl[$i]{bl[$i]=d}cy[$i]=cy[$i].min(c1.1-c0.1);ins[$i]=ins[$i].min(c1.0-c0.0);r}}}
  let mut x=0u64; tm!(0,{for b in (0..len).step_by(64){let(i,w,o,nl)=classify(unsafe{src.as_ptr().add(b)});x^=i^w.rotate_left(3)^o^nl}}); std::hint::black_box(x);
  tm!(1,{let mut n=0usize;let mut pv=0;for b in (0..len).step_by(64){let(id,ws,_,_)=classify(unsafe{src.as_ptr().add(b)});let mut s=!ws&!(id&(id<<1|pv));pv=id>>63;while s!=0{unsafe{*o2.add(n)=(b as u32)+s.trailing_zeros()};n+=1;s&=s-1}}std::hint::black_box(n)});
  let syms=Syms::new(len,1); n1=tm!(2,lex(&src,0,len,o1,&syms,None,None)).ok().unwrap();
  let mut t=T::new((len/400).max(4096).next_power_of_two()); n2=tm!(3,uni(&src,len,o2,&mut t)); 
  let mut t=T::new((len/400).max(4096).next_power_of_two()); let n3=tm!(4,uni2(&src,len,o2,&mut t));
  if r==0{let d=(0..n1.max(n2)).find(|&i|unsafe{*o1.add(i)!=*o2.add(i)});println!("tokens {n1} {n2} first difference {d:?}");if let Some(d)=d{for i in d.saturating_sub(4)..d+4{unsafe{print!("{}/{}:{}/{} ",*o1.add(i)&63,*o1.add(i)>>6,*o2.add(i)&63,*o2.add(i)>>6)}}println!()}} }
 for (i,n) in ["stage1 bitmaps only","+ extract starts","current lexer","uniform-path lexer","uniform, idents<=16"].iter().enumerate(){println!("{n:22} {:.2} ms  {:.1} cycles/tok {:.1} instr/tok",bl[i],cy[i] as f64/n1 as f64,ins[i] as f64/n1 as f64)} }

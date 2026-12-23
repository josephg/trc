// `core::net`: parsing, printing, order, conversions.
use std::net::*;
fn main() {
    for s in ["127.0.0.1", "255.255.255.256", "1.2.3", "01.2.3.4", "::1", "::", "2001:db8::ff00:42:8329", "::ffff:1.2.3.4", "1:2:3:4:5:6:7:8:9", "fe80::1%3", ""] {
        println!("{s}: {:?} {:?} {:?}", s.parse::<IpAddr>(), s.parse::<Ipv4Addr>().map(|a| a.octets()), s.parse::<Ipv6Addr>().map(|a| a.segments()));
        if let Ok(a) = s.parse::<IpAddr>() { println!("[{a:>20}] [{a:<45}] {} {} {} {a:?}", a.is_loopback(), a.is_unspecified(), a.is_multicast()); }
    }
    for s in ["1.2.3.4:80", "[::1]:443", "[fe80::1%5]:1", "1.2.3.4:65536", "1.2.3.4", "[::1]"] { match s.parse::<SocketAddr>() { Ok(a) => println!("{a} {a:?} {} {} {}", a.ip(), a.port(), a.is_ipv4()), Err(e) => println!("{e} {e:?}") } }
    let a = Ipv4Addr::new(192, 168, 0, 7); println!("{} {} {} {} {:?}", a.is_private(), a.is_broadcast(), a.to_ipv6_mapped(), u32::from(a), a.max(Ipv4Addr::LOCALHOST)); println!("{}", Ipv4Addr::from(0x01020304u32));
    let mut l = [IpAddr::from([1, 2, 3, 4]), IpAddr::V6(Ipv6Addr::LOCALHOST), IpAddr::from([1, 2, 3, 3])]; l.sort(); println!("{l:?}");
    let b = Ipv6Addr::new(0xfe80, 0, 0, 0, 1, 0, 0, 1); println!("{b} {} {:?} {:x}", b.is_unicast_link_local(), b.to_ipv4(), u128::from(b)); println!("{:?}", SocketAddr::from((a, 8080))); println!("{}", SocketAddrV6::new(b, 1, 2, 3));
    println!("{} {} {}", size_of::<IpAddr>(), size_of::<SocketAddr>(), size_of::<Option<IpAddr>>());
}

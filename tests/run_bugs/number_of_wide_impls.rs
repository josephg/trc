// Which impl is meant for an open number is looked for among all of them, one for `i128` too: that alone makes the
// number no `i128` (`core::net`'s parser, once another crate had such impls).
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
fn main() {
    for s in ["1.2.3.4", "2001:db8::ff00:42:8329", "::ffff:1.2.3.4", "1:2:3:4:5:6:7:8:9"] {
        println!("{:?} {:?}", s.parse::<IpAddr>(), s.parse::<Ipv6Addr>().map(|a| a.segments()));
    }
    println!("{:?}", "[fe80::1%5]:1".parse::<SocketAddr>());
}

mod m { fn priv_() {} } fn main() { use m::priv_; priv_(); }

use inner::NUMBER as main; //~ ERROR

mod inner {
    pub const NUMBER: u8 = 1;
}

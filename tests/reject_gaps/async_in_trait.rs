// Only a trait that others can name.
//@ edition: 2021
#![deny(async_fn_in_trait)]
#![allow(dead_code)]

pub trait Open {
    async fn a(&self); //~ ERROR use of `async fn` in public traits is discouraged
    fn b(&self) -> impl std::future::Future<Output = ()> + Send;
}

mod hidden {
    pub trait Closed {
        async fn a(&self);
    }
}

trait Own {
    async fn a(&self);
}

fn main() {}

#[path = "lib.rs"]
mod lease;
use lease::Decision::*;
use std::io::Read;
fn main() {
    let mut b = vec![];
    std::io::stdin().take(4097).read_to_end(&mut b).unwrap();
    println!(
        "{}",
        match lease::parse(&b) {
            Some(Stale) => "stale",
            Some(OnTime) => "on-time",
            Some(Late) => "late",
            None => {
                eprintln!("invalid");
                std::process::exit(2)
            }
        }
    )
}

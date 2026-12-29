#[path = "lib.rs"]
mod lease;
#[unsafe(no_mangle)]
pub extern "C" fn rust_lease(a: u32, b: u32, d: u32, t: u32) -> u32 {
    let x = [a, b, d, t];
    if x.iter().any(|v| *v > 999999) {
        return 0;
    }
    match lease::decide(x.map(u64::from)) {
        lease::Decision::Stale => 1,
        lease::Decision::OnTime => 2,
        lease::Decision::Late => 3,
    }
}

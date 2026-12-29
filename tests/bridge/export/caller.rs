// Disposable Linux probe only. Declarations match out.h emitted by this build.
#[link(name = "lease")]
unsafe extern "C" {
    fn blood_thread_enter() -> i32;
    fn blood_thread_leave();
    fn blood_last_trap_code() -> i32;
    fn lease(a: u32, b: u32, d: u32, t: u32) -> u32;
}
fn main() {
    // SAFETY: one registered thread, no pointers or ownership transfer. Read
    // the trap code immediately on the same thread before another export.
    unsafe {
        assert_eq!(blood_thread_enter(), 0);
        for row in include!("cases.rs") {
            let [a, b, d, t, want]: [u32; 5] = row;
            let got = lease(a, b, d, t);
            assert_eq!(blood_last_trap_code(), 0);
            assert_eq!(got, want);
        }
        blood_thread_leave();
    }
}

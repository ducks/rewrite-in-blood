mod first { pub fn open() -> usize { 1 } }
mod second { pub fn open() -> usize { 2 } }
use first::open as pick;
pub fn run() -> usize { pick() }
pub fn dynamic(pick: fn() -> usize) -> usize { pick() }
pub fn clock_input(time: u32) -> u32 { time + 1 }
pub struct Task;
impl Task { pub fn apply(&self) -> bool { true } }
pub use second::open;
#[cfg(unix)]
pub fn unknown() { platform() }

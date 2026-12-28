// Orders A and B are accepted in that order. Keep it on a tie.
pub fn dispatch(a: u32, b: u32) -> &'static str {
    if a <= b { "AB" } else { "BA" }
}

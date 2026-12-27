#[derive(Debug, PartialEq)]
pub enum Decision {
    Stale,
    OnTime,
    Late,
}
pub fn decide([current, generation, deadline, arrival]: [u64; 4]) -> Decision {
    if current != generation {
        Decision::Stale
    } else if arrival <= deadline {
        Decision::OnTime
    } else {
        Decision::Late
    }
}
pub fn parse(b: &[u8]) -> Option<Decision> {
    if b.len() > 4096 {
        return None;
    }
    let text = std::str::from_utf8(b).ok()?;
    let fields = text
        .strip_suffix('\n')
        .unwrap_or(text)
        .split(' ')
        .map(|s| {
            if !s.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            s.parse::<u64>().ok().filter(|n| *n <= 999999)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(decide(fields.try_into().ok()?))
}
#[test]
fn precedence() {
    assert_eq!(decide([1, 2, 0, 1]), Decision::Stale);
    assert_eq!(decide([1, 1, 1, 1]), Decision::OnTime);
}

include!("original.rs");
fn main() {
    let text = std::io::read_to_string(std::io::stdin()).unwrap();
    let samples = text
        .lines()
        .map(|row| {
            row.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| row.parse().ok())
                .flatten()
        })
        .collect::<Option<Vec<u64>>>();
    let Some(samples) = samples else {
        eprintln!("invalid");
        std::process::exit(2)
    };
    for value in ranks(samples) {
        println!("{value}");
    }
}
#[test]
fn boundary() {
    assert_eq!(ranks((1..=100).collect()), [50, 95, 99]);
}

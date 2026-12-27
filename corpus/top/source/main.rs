include!("original.rs");

fn parse(text: &str) -> Option<Vec<(String, u32)>> {
    let mut rows = Vec::new();
    for row in text.lines() {
        let (key, count) = row.split_once(' ')?;
        if key.is_empty()
            || !key.bytes().all(|b| b.is_ascii_lowercase())
            || !count.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        rows.push((key.to_owned(), count.parse().ok()?));
    }
    Some(rows)
}
fn main() {
    let input = std::io::read_to_string(std::io::stdin()).unwrap();
    let Some(rows) = parse(&input) else {
        eprintln!("invalid");
        std::process::exit(2)
    };
    for (name, count) in top(rows, 5) {
        println!("{name} {count}");
    }
}
#[test]
fn break_ties_before_limit() {
    let rows = parse("z 7\na 7\nx 0").unwrap();
    assert_eq!(top(rows, 1), vec![("a".into(), 7)]);
}

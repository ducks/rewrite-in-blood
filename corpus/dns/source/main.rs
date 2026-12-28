include!("original.rs");
fn main() {
    let text = std::io::read_to_string(std::io::stdin()).unwrap();
    let rows = text.lines().map(String::from).collect::<Vec<_>>();
    let mut output = String::new();
    for row in normalized(&rows) {
        output.push_str(&row);
        output.push('\n');
    }
    std::fs::write("records.txt", output).unwrap();
}
#[test]
fn case_sensitive() {
    assert_eq!(
        normalized(&["a".into(), "A".into(), "a".into()]),
        ["A", "a"]
    );
}

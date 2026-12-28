use std::time::SystemTime as Clock;
mod audit;
mod rules;
use rules::dispatch;

fn timestamp() -> std::time::SystemTime { Clock::now() }
pub fn stamp() -> std::time::SystemTime { timestamp() }

fn parse(line: &str) -> Option<(u32,u32)> {
    let (a,b)=line.trim_end().split_once(' ')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}
fn main(){
    let line=std::io::read_to_string(std::io::stdin()).unwrap();
    let Some((a,b))=parse(&line) else {eprintln!("invalid");std::process::exit(2)};
    let _audit_time=stamp();
    let report=dispatch(a,b);
    println!("{report}");
}

#[test]
fn preserves_acceptance(){let value=dispatch(3,3);assert_eq!(value,"AB");}

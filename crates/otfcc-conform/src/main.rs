//! `otfcc-conform FONT...`: prints every rule each font breaks.
//!
//! Exits with 1 when a font breaks a rule, and with 2 when a file cannot be
//! read or is not a single font.
use otfcc_conform::{Outcome, Requirement, check};
use std::process::ExitCode;

fn main() -> ExitCode {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: otfcc-conform FONT...");
        return ExitCode::from(2);
    }
    let (mut failed, mut unreadable) = (0usize, 0usize);
    for path in &paths {
        let results = match std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|data| check(&data).map_err(|e| e.to_string()))
        {
            Ok(results) => results,
            Err(why) => {
                eprintln!("{path}: {why}");
                unreadable += 1;
                continue;
            }
        };
        let mut broke_a_rule = false;
        for result in results {
            let level = match result.rule.requirement {
                Requirement::Must => "must",
                Requirement::Should => "should",
                Requirement::Defined => "defined",
            };
            match result.outcome {
                Outcome::Pass | Outcome::NotApplicable(_) => {}
                Outcome::Undecided(why) => {
                    println!("{path}: UNDECIDED {} ({level}): {why}", result.rule.id);
                }
                Outcome::Fail(messages) => {
                    broke_a_rule = true;
                    for message in messages {
                        println!("{path}: FAIL {} ({level}): {message}", result.rule.id);
                    }
                }
            }
        }
        failed += usize::from(broke_a_rule);
    }
    println!(
        "{} fonts, {failed} break a rule, {unreadable} not read",
        paths.len()
    );
    if unreadable > 0 {
        ExitCode::from(2)
    } else if failed > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

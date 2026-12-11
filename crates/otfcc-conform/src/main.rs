//! `otfcc-conform [--document NAME] FONT...`: prints every rule each font
//! breaks, or only the rules of one document. `otfcc-conform --rules` lists
//! the rules and where each is written, and `--rules-tsv` the same as one
//! tab-separated line for each rule.
//!
//! Exits with 1 when a font breaks a rule, and with 2 when a file cannot be
//! read or is not a single font, or when the output cannot be written.
use otfcc_conform::{Outcome, RULES, Requirement, check};
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str =
    "usage: otfcc-conform [--document NAME] FONT...\n       otfcc-conform --rules | --rules-tsv";

fn level(requirement: Requirement) -> &'static str {
    match requirement {
        Requirement::Must => "must",
        Requirement::Should => "should",
        Requirement::Defined => "defined",
    }
}

/// Prints a line, and leaves `main` when the output is closed: a reader such
/// as `head` may stop before the last line.
macro_rules! say {
    ($out:expr, $($arg:tt)*) => {
        if writeln!($out, $($arg)*).is_err() {
            return ExitCode::from(2);
        }
    };
}

fn main() -> ExitCode {
    let mut out = std::io::stdout().lock();
    let mut paths = Vec::new();
    let mut document = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--rules" => {
                for rule in RULES {
                    say!(
                        out,
                        "{} ({}): {}\n    {}, {}",
                        rule.id,
                        level(rule.requirement),
                        rule.summary,
                        rule.source.document.title(),
                        rule.source.section
                    );
                }
                return ExitCode::SUCCESS;
            }
            "--rules-tsv" => {
                for rule in RULES {
                    say!(
                        out,
                        "{}\t{}\t{}\t{}\t{}\t{}",
                        rule.id,
                        level(rule.requirement),
                        rule.source.document.name(),
                        rule.source.chapter,
                        rule.source.section,
                        rule.quote
                    );
                }
                return ExitCode::SUCCESS;
            }
            "--document" => {
                let name = args.next();
                if !RULES
                    .iter()
                    .any(|rule| Some(rule.source.document.name()) == name.as_deref())
                {
                    eprintln!("--document takes one of: opentype, adobe-5176");
                    return ExitCode::from(2);
                }
                document = name;
            }
            _ => paths.push(arg),
        }
    }
    if paths.is_empty() {
        eprintln!("{USAGE}");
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
            if document
                .as_deref()
                .is_some_and(|name| name != result.rule.source.document.name())
            {
                continue;
            }
            let level = level(result.rule.requirement);
            match result.outcome {
                Outcome::Pass | Outcome::NotApplicable(_) => {}
                Outcome::Undecided(why) => {
                    say!(out, "{path}: UNDECIDED {} ({level}): {why}", result.rule.id);
                }
                Outcome::Fail(messages) => {
                    broke_a_rule = true;
                    for message in messages {
                        say!(out, "{path}: FAIL {} ({level}): {message}", result.rule.id);
                    }
                }
            }
        }
        failed += usize::from(broke_a_rule);
    }
    say!(
        out,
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

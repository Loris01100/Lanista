//! Runs the `learned` binary: it measures the exported networks, or says there are none,
//! and a bad argument is refused.

use std::process::Command;

fn learned(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_learned"))
        .args(args)
        .output()
        .expect("run learned")
}

#[test]
fn it_measures_the_exported_networks_or_says_there_are_none() {
    let output = learned(&[
        "--duels",
        "3",
        "--min-win-rate",
        "0",
        "--min-recruit-win-rate",
        "0",
        "--replays",
        "3",
    ]);
    let text = String::from_utf8(output.stdout).expect("UTF-8 output");
    if text.contains("no network in") {
        // The placeholder models of assets/ai/ have no network yet.
        assert_eq!(output.status.code(), Some(1));
    } else {
        assert!(output.status.success(), "{text}");
        assert!(text.contains("replays the same"));
    }
    assert!(text.contains("gladiateur"));
}

#[test]
fn a_bad_argument_is_refused() {
    assert_eq!(learned(&["--nope"]).status.code(), Some(2));
    assert_eq!(learned(&["--duels", "0"]).status.code(), Some(2));
    assert_eq!(learned(&["--min-win-rate", "101"]).status.code(), Some(2));
    assert_eq!(
        learned(&["--min-recruit-win-rate", "101"]).status.code(),
        Some(2)
    );
}

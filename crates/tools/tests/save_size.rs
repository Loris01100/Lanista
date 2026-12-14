//! Runs the `save_size` binary: one season's save is weighed, and a bad argument is
//! refused.

use std::process::Command;

fn save_size(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_save_size"))
        .args(args)
        .output()
        .expect("run save_size")
}

#[test]
fn one_season_is_weighed() {
    let output = save_size(&["--seasons", "1"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).expect("UTF-8 output");
    for expected in [
        "season 1: ",
        " MB, written in ",
        "rivals[].fighters",
        "fighters retired",
    ] {
        assert!(text.contains(expected), "no {expected:?} in the output");
    }
}

#[test]
fn an_unknown_argument_is_refused() {
    assert_eq!(save_size(&["--nope"]).status.code(), Some(2));
}

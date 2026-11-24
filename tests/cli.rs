use std::process::Command;

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_cargo-aoc"))
        .args(args)
        .output()
        .expect("start cargo-aoc")
}

#[test]
fn cargo_plugin_prefix_and_direct_invocation_offer_help() {
    for args in [&["--help"][..], &["aoc", "--help"][..]] {
        let result = cli(args);
        assert!(result.status.success());
        assert!(String::from_utf8_lossy(&result.stdout).contains("new-year"));
    }
}

#[test]
fn conflicting_selectors_and_inapplicable_flags_fail_before_io() {
    for args in [
        &["run", "--day", "1", "--all"][..],
        &["run", "--day", "1", "--tool", "perf"][..],
        &["complete", "--day", "1", "--part", "0"][..],
    ] {
        let result = cli(args);
        assert_eq!(result.status.code(), Some(2));
        assert!(!result.stderr.is_empty());
    }
}

use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hidn"))
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .expect("Launch the CLI")
}

#[test]
fn help_version_presets_and_plain_output() {
    for (args, expected) in [
        ("--version", concat!("hidn ", env!("CARGO_PKG_VERSION"))),
        ("--help", "Stay signed in. Stay private."),
        ("presets", "web.telegram.org"),
        ("lock --help", "--no-close-tabs"),
    ] {
        let out = invoke(&args.split_whitespace().collect::<Vec<_>>());
        assert_eq!(out.status.code(), Some(0));
        assert!(out.stderr.is_empty());
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains(expected));
        assert!(!text.contains('\x1b') && !text.contains("__apply-hosts"));
    }
}
#[test]
fn parse_errors_and_invalid_helper_requests_never_touch_hosts() {
    for args in [
        &["lock", "--close-tabs", "--no-close-tabs"][..],
        &["__apply-hosts", "invalid"],
        &["__apply-hosts", "--path", "anything"],
        &["reset", "--yes"],
    ] {
        let out = invoke(args);
        assert_eq!(out.status.code(), Some(1));
        assert!(!out.stderr.is_empty());
        assert!(out.stdout.is_empty());
    }
}

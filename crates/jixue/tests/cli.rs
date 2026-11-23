use std::process::{Command, Output};

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jixue"))
        .args(arguments)
        .output()
        .expect("the built jixue binary should run")
}

#[test]
fn help_and_version_work_without_opening_a_window() {
    let help = run(&["--help"]);
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("个人工具箱"));
    assert!(help.contains("Windows"));
    assert!(help.contains("macOS"));
    assert!(help.contains("Linux"));
    let version = run(&["--version"]);
    assert!(version.status.success());
    assert!(
        String::from_utf8(version.stdout)
            .unwrap()
            .contains(env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn unknown_argument_returns_an_actionable_error() {
    let output = run(&["--unknown-option"]);
    assert!(!output.status.success());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("未知参数"));
    assert!(error.contains("--help"));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn unsupported_clone_commands_fail_before_initializing_the_feature() {
    for arguments in [&["clone", "status"][..], &["--data-dir", "unused"][..]] {
        let output = run(arguments);
        assert!(!output.status.success());
        assert!(String::from_utf8(output.stderr).unwrap().contains("macOS"));
    }
}

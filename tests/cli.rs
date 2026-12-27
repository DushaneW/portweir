use std::process::Command;

fn render(path: &str, extra: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_portweir"))
        .args(["render", path])
        .args(extra)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn observe_is_default() {
    let rules = render("examples/web.toml", &[]);
    assert!(!rules.contains("drop"));
    assert!(!rules.contains("flush"));
    assert!(rules.starts_with("create table inet portweir\n"));
    assert!(!rules.contains("delete "));
    assert!(rules.contains("iifname \"lo\" return"));
    assert!(rules.contains("tcp flags & (fin | syn | rst | ack) == syn"));
}

#[test]
fn enforcement_covers_both_families() {
    let rules = render("examples/game.toml", &["--enforce"]);
    assert_eq!(rules.matches("counter drop").count(), 3);
    assert!(rules.contains("ip6 saddr"));
    assert!(rules.contains("ip saddr"));
}

#[test]
fn rejects_unknown_options() {
    let result = Command::new(env!("CARGO_BIN_EXE_portweir"))
        .args(["render", "examples/web.toml", "--force"])
        .output()
        .unwrap();
    assert!(!result.status.success());
}

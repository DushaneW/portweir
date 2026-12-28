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

#[test]
fn offline_summary_follows_dispatch_order() {
    let output = Command::new(env!("CARGO_BIN_EXE_portweir"))
        .args(["summary", "examples/all.toml"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.find("udp_27015").unwrap() < text.find("udp_all").unwrap());
    assert!(text.contains("16000000 B/s + 4000000 B burst"));
    assert!(text.contains("Check management access"));
    assert!(!text.contains("create table"));
}

#[test]
fn summary_rejects_enforcement_flag() {
    let result = Command::new(env!("CARGO_BIN_EXE_portweir"))
        .args(["summary", "examples/api.toml", "--enforce"])
        .output()
        .unwrap();
    assert!(!result.status.success());
}

use std::process::Command;

#[test]
fn validate_continues_after_bad_input() {
    let run = Command::new(env!("CARGO_BIN_EXE_portweir"))
        .args(["validate", "Cargo.toml", "examples/cs2.toml", "README.md"])
        .output()
        .unwrap();
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stdout).contains("cs2.toml: OK"));
    assert!(String::from_utf8_lossy(&run.stderr).contains("2 invalid profiles"));
}

#[test]
fn piped_profile_renders_like_a_file() {
    let file = std::fs::File::open("examples/web.toml").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_portweir"))
        .args(["render", "-"])
        .stdin(file)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        render("examples/web.toml", &[])
    );
}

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
fn all_profiles_render_in_both_modes_with_identical_rule_order() {
    let mut count = 0;
    for entry in std::fs::read_dir("examples").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "toml") {
            continue;
        }
        let file = path.to_str().unwrap();
        let observe = render(file, &[]);
        let enforce = render(file, &["--enforce"]);
        assert!(!observe.contains(" drop "), "{file}");
        assert!(enforce.contains("counter drop"), "{file}");
        assert_eq!(
            observe,
            enforce.replace("counter drop", "counter return"),
            "{file}"
        );
        count += 1;
    }
    assert!(count >= 10);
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
fn single_service_summary_has_a_stable_count_header() {
    let output = Command::new(env!("CARGO_BIN_EXE_portweir"))
        .args(["summary", "examples/cs2.toml"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(
        output
            .stdout
            .starts_with(b"Rules: 1 | Trusted: 0 | Blocked: 0\n")
    );
}

#[test]
fn summary_rejects_enforcement_flag() {
    let result = Command::new(env!("CARGO_BIN_EXE_portweir"))
        .args(["summary", "examples/api.toml", "--enforce"])
        .output()
        .unwrap();
    assert!(!result.status.success());
}

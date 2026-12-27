mod policy;

use std::env;
use std::fs;
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "usage: portweir render|check|apply FILE [--enforce]
       portweir status|remove";

fn nft(args: &[&str], input: Option<&str>) -> Result<(), String> {
    let mut child = Command::new("/usr/sbin/nft")
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()
        .map_err(|e| format!("cannot start /usr/sbin/nft: {e}"))?;
    let sent = match (child.stdin.take(), input) {
        (Some(mut pipe), Some(rules)) => pipe.write_all(rules.as_bytes()),
        _ => Ok(()),
    };
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("nft failed ({status})"));
    }
    sent.map_err(|e| e.to_string())
}

fn run(args: &[String]) -> Result<(), String> {
    match args {
        [cmd] if cmd == "status" => return nft(&["-t", "list", "table", "inet", "portweir"], None),
        [cmd] if cmd == "remove" => return nft(&["-f", "-"], Some(policy::REMOVE)),
        [cmd] if cmd == "--help" => {
            println!("{USAGE}");
            return Ok(());
        }
        _ => {}
    }
    let [cmd, path, options @ ..] = args else {
        return Err(USAGE.into());
    };
    let enforce = match options {
        [] => false,
        [flag] if flag == "--enforce" => true,
        _ => return Err(USAGE.into()),
    };
    if !matches!(cmd.as_str(), "render" | "check" | "apply") {
        return Err(USAGE.into());
    }
    let config = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let rules = policy::render(&config, enforce)?;
    if cmd == "render" {
        print!("{rules}");
        return Ok(());
    }
    nft(&["-c", "-f", "-"], Some(&rules))?;
    if cmd == "apply" {
        nft(&["-f", "-"], Some(&rules))?;
        println!(
            "active mode: {}",
            if enforce { "enforce" } else { "observe" }
        );
    }
    Ok(())
}
fn main() -> ExitCode {
    match run(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("portweir: {e}");
            ExitCode::FAILURE
        }
    }
}

mod policy;

use std::env;
use std::fs;
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "usage: portweir summary FILE
       portweir validate FILE...
       portweir diff OLD NEW
       portweir lookup FILE tcp|udp PORT
       portweir render|check|apply FILE [--enforce]
       portweir status|remove
Use - as FILE for summary and render to read standard input.";

const NFT: &str = "/usr/sbin/nft";

fn table_exists() -> Result<bool, String> {
    let output = Command::new(NFT)
        .args(["list", "tables", "inet"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cannot list nftables tables: {e}"))?;
    if !output.status.success() {
        return Err("cannot determine whether the Portweir table exists".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.trim() == "table inet portweir"))
}

fn nft(args: &[&str], input: Option<&str>) -> Result<(), String> {
    let mut child = Command::new(NFT)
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

fn read_profile(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn run(args: &[String]) -> Result<(), String> {
    match args {
        [cmd, file, protocol, port] if cmd == "lookup" => {
            let port = port.parse::<u16>().map_err(|_| "invalid port")?;
            println!("{}", policy::lookup(&read_profile(file)?, protocol, port)?);
            return Ok(());
        }
        [cmd, old, new] if cmd == "diff" => {
            let changes = policy::diff(&read_profile(old)?, &read_profile(new)?)?;
            print!("{changes}");
            return Ok(());
        }
        [cmd, files @ ..] if cmd == "validate" && !files.is_empty() => {
            let mut failed = 0;
            for file in files {
                match read_profile(file).and_then(|input| policy::validate(&input)) {
                    Ok(count) => println!("{file}: OK ({count} bindings)"),
                    Err(error) => {
                        eprintln!("{file}: {error}");
                        failed += 1;
                    }
                }
            }
            return if failed == 0 {
                Ok(())
            } else {
                Err(format!("{failed} invalid profiles"))
            };
        }
        [cmd] if cmd == "status" => return nft(&["-t", "list", "table", "inet", "portweir"], None),
        [cmd] if cmd == "remove" => {
            if table_exists()? {
                nft(&["-f", "-"], Some(policy::REMOVE))?;
            }
            return Ok(());
        }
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
    if !matches!(cmd.as_str(), "render" | "check" | "apply" | "summary")
        || (cmd == "summary" && enforce)
    {
        return Err(USAGE.into());
    }
    let config = if path == "-" && matches!(cmd.as_str(), "summary" | "render") {
        std::io::read_to_string(std::io::stdin().lock()).map_err(|e| e.to_string())?
    } else {
        read_profile(path)?
    };
    if cmd == "summary" {
        print!("{}", policy::summary(&config)?);
        return Ok(());
    }
    let mut rules = policy::render(&config, enforce)?;
    if cmd == "render" {
        print!("{rules}");
        return Ok(());
    }
    if table_exists()? {
        rules.insert_str(0, policy::REMOVE);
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

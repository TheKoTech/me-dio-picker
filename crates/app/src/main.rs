//! `mdp` binary entry point and command line. Spec: docs/spec/cli.md. Hands the command to the
//! running mdp, or becomes it ([`mdp::service`]).

use mdp::Launch;
use mdp::service::{self, Command, link};
use std::process::ExitCode;

const USAGE: &str =
    "usage: mdp [--gallery <name or folder>] [--add [FILE] | --import-from-clipboard]
       mdp --quit";

fn args() -> Result<Command, String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let gallery = match args.iter().position(|a| a == "--gallery") {
        Some(i) if i + 1 < args.len() => {
            let name = args.remove(i + 1);
            args.remove(i);
            Some(name)
        }
        Some(_) => return Err(USAGE.into()),
        None => None,
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let launch = match (&args[..], &gallery) {
        (["--quit"], None) => return Ok(Command::Quit),
        (["--service"], None) => return Ok(Command::Service),
        (["--link", uri], None) => return link::parse(uri).map(Command::Link),
        ([], _) => Launch::Gallery,
        (["--add"], _) => Launch::Pick,
        (["--add", file], _) => Launch::Add((*file).into()),
        (["--import-from-clipboard"], _) => Launch::Clipboard,
        _ => return Err(USAGE.into()),
    };
    Ok(Command::Launch { gallery, launch })
}

fn main() -> ExitCode {
    match args() {
        Ok(command) => service::run(command),
        Err(usage) => {
            eprintln!("{usage}");
            ExitCode::from(2)
        }
    }
}

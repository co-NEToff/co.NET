use clap::Parser;
use conet::cli::{execute, Cli};
use std::process;

fn main() {
    let cli = Cli::parse();
    if let Err(err) = execute(cli) {
        eprintln!("Error: {err}");
        process::exit(1);
    }
}

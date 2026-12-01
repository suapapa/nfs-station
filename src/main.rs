#![forbid(unsafe_code)]

use clap::Parser;
use nfs_station::cli::{Cli, run_command};
use nfs_station::ui;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        None => {
            ui::run();
            ExitCode::SUCCESS
        }
        Some(cmd) => run_command(cmd),
    }
}

/*
  crates/aiqiezi-cli/src/main.rs
  Copyright 2026 aiqiezi. All rights reserved.
  Use of this source code is governed by the AGPL-3.0
  license that can be found in the LICENSE file.
*/

mod cli;
mod cli_commands;
mod daemon;
mod history;
mod local_control;
mod lock;
mod logging;
mod shutdown;
mod version;

use std::process::ExitCode;

use aiqiezi_client::ClientConfig;
use clap::Parser;

use crate::cli::Cli;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let config = ClientConfig::from_env()?;
    logging::init(&config)?;
    let json = cli.json;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    runtime.block_on(cli_commands::run(cli.command, config, json))
}

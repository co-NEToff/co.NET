use crate::compiler::{compile, run, validate_arch, validate_chip, validate_target};
use crate::editions::create_all_editions;
use clap::{Args, Parser, Subcommand};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CliError {
    #[error("Compilation failed: {0}")]
    CompilationFailed(String),
    #[error("Execution failed: {0}")]
    ExecutionFailed(String),
    #[error("Unknown target: {0}")]
    UnknownTarget(String),
    #[error("Unknown architecture: {0}")]
    UnknownArch(String),
    #[error("Unknown chip: {0}")]
    UnknownChip(String),
    #[error("Edition creation failed: {0}")]
    EditionError(String),
}

#[derive(Args, Debug, Clone)]
pub struct TargetArgs {
    #[arg(short, long, default_value = "net")]
    pub target: String,

    #[arg(short, long, default_value = "x86_64")]
    pub arch: String,

    #[arg(long)]
    pub chip: Option<String>,
}

#[derive(Parser, Debug)]
#[command(name = "co", about = "Co .NET Compiler v0.2.0", version = "0.2.0")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Compile a .co file
    Compile {
        file: String,
        #[command(flatten)]
        target: TargetArgs,
        #[arg(short, long)]
        output: Option<String>,
    },
    /// Compile and run a .co file
    Run {
        file: String,
        #[command(flatten)]
        target: TargetArgs,
    },
    /// Create all special editions
    Editions {
        #[arg(short, long, default_value = "special-editions")]
        out_dir: String,
    },
    /// Show help
    Help,
}

pub fn execute(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Commands::Compile {
            file,
            target,
            output,
        } => {
            validate_target(&target.target)?;
            validate_arch(&target.arch)?;
            validate_chip(target.chip.as_deref())?;
            compile(
                &file,
                &target.target,
                &target.arch,
                target.chip.as_deref(),
                output.as_deref(),
            )
            .map_err(CliError::CompilationFailed)?;
            Ok(())
        }
        Commands::Run { file, target } => {
            validate_target(&target.target)?;
            validate_arch(&target.arch)?;
            validate_chip(target.chip.as_deref())?;
            run(
                &file,
                &target.target,
                &target.arch,
                target.chip.as_deref(),
            )
            .map_err(CliError::ExecutionFailed)?;
            Ok(())
        }
        Commands::Editions { out_dir } => {
            create_all_editions(&out_dir).map_err(CliError::EditionError)?;
            Ok(())
        }
        Commands::Help => {
            show_help();
            Ok(())
        }
    }
}

fn show_help() {
    println!(
        "\
Co .NET Compiler v0.2.0

Usage:
  co compile <file> [--target net|os|browser|embedded] [--arch x86_64|arm|arm64|riscv32|riscv64|mips|xtensa] [--chip <chip>] [-o <output>]
  co run <file> [--target net|os|browser|embedded] [--arch <arch>] [--chip <chip>]
  co editions [--out-dir <dir>]
  co help

Targets:
  net       Server and utilities (clang + libcurl)
  os        System programming (clang + libc / freestanding)
  browser   Web applications (Node.js / wasm)
  embedded  Microcontrollers & IoT (esp32, rp2040, stm32f103)

Editions:
  router, os-kernel, iot-sensor, stm32-blink, esp32-wifi, rpi-pico,
  web-server, network-scanner, bootloader, driver-template"
    );
}

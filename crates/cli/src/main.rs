//! Command-line interface of kaleidata.
//!
//! Serves the web app, and runs the core of the web app on files natively.
//! Data never leaves the machine: no command sends or logs it.

mod analyze;
mod headers;
mod serve;
mod site;

use std::error::Error;
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Draws every chart that your data can make, without sending the data anywhere.
#[derive(Parser)]
#[command(name = "kaleidata", version, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the web app. Data stays in the browser; this only sends the app's files
    Serve {
        /// Address to listen on. Use 0.0.0.0 to let other machines connect
        #[arg(long, default_value_t = IpAddr::V4(Ipv4Addr::LOCALHOST))]
        host: IpAddr,
        /// Port to listen on. 0 picks a free one
        #[arg(long, default_value_t = 8080)]
        port: u16,
    },
    /// List the charts that a CSV, TSV, JSON or NDJSON file can make, as JSON
    Analyze {
        /// File to read. Use - to read standard input
        input: PathBuf,
        /// Write the JSON to this file instead of standard output
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Seed for sampling large data. The same seed gives the same charts
        #[arg(long, default_value_t = 0)]
        seed: u32,
        /// Indent the JSON
        #[arg(long)]
        pretty: bool,
    },
    /// Print the licenses of the software in this binary
    Licenses,
}

fn main() -> ExitCode {
    let Cli { command } = Cli::parse();
    let result = match command {
        Command::Serve { host, port } => serve::run((host, port).into()),
        Command::Analyze {
            input,
            output,
            seed,
            pretty,
        } => analyze::run(&analyze::Options {
            input,
            output,
            seed,
            pretty,
        })
        .map_err(Into::into),
        Command::Licenses => print_licenses(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_licenses() -> Result<(), Box<dyn Error>> {
    match io::stdout().write_all(site::licenses()?) {
        // Closed early, as by `kaleidata licenses | head`.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => Ok(result?),
    }
}

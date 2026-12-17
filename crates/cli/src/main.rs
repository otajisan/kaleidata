//! Command-line interface of kaleidata.
//!
//! For now it only serves the web app; data commands arrive in M5.

mod headers;
mod serve;
mod site;

use std::error::Error;
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr};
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
    /// Print the licenses of the software in this binary
    Licenses,
}

fn main() -> ExitCode {
    let Cli { command } = Cli::parse();
    let result = match command {
        Command::Serve { host, port } => serve::run((host, port).into()),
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

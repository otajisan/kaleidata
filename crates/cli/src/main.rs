//! Command-line interface of kaleidata.
//!
//! Serves the web app, and runs the core of the web app on files natively.
//! Data never leaves the machine: no command sends or logs it.

mod analyze;
mod headers;
mod serve;
mod site;
mod viewer;

use std::error::Error;
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::error::ErrorKind;
use clap::{CommandFactory, Parser, Subcommand};

use analyze::{Format, Theme};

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
    /// List the charts that a CSV, TSV, JSON or NDJSON file can make, as JSON or
    /// as an HTML page that draws them offline
    Analyze {
        /// File to read. Use - to read standard input
        input: PathBuf,
        /// Write to this file instead of standard output
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// What to write
        #[arg(long, value_enum, default_value_t = Format::Json)]
        format: Format,
        /// Colours of the HTML page [default: light]
        #[arg(long, value_enum)]
        theme: Option<Theme>,
        /// Seed for sampling large data. The default is the web app's, and the
        /// same seed gives the same charts
        #[arg(long, default_value_t = analyze::DEFAULT_SEED)]
        seed: u32,
        /// Indent the JSON
        #[arg(long)]
        pretty: bool,
        /// Largest input to read, in MB (1,048,576 bytes). Data takes about 5
        /// times its size in memory, and up to about 30 times when most cells
        /// are empty
        #[arg(
            long,
            value_name = "MB",
            default_value_t = analyze::DEFAULT_MAX_INPUT_MB,
            value_parser = clap::value_parser!(u64).range(1..)
        )]
        max_input_mb: u64,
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
            format,
            theme,
            seed,
            pretty,
            max_input_mb,
        } => {
            match (format, theme.is_some(), pretty) {
                (Format::Json, true, _) => conflict("--theme needs --format html"),
                (Format::Html, _, true) => conflict("--pretty needs --format json"),
                _ => {}
            }
            analyze::run(&analyze::Options {
                input,
                output,
                format,
                theme: theme.unwrap_or(Theme::Light),
                seed,
                pretty,
                max_input_mb,
            })
            .map_err(Into::into)
        }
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

/// Exits as clap does for options of `analyze` that cannot be used together.
fn conflict(message: &str) -> ! {
    let mut command = Cli::command();
    // Names the subcommands after the binary, as parsing does.
    command.build();
    match command.find_subcommand_mut("analyze") {
        Some(analyze) => analyze.error(ErrorKind::ArgumentConflict, message).exit(),
        None => command.error(ErrorKind::ArgumentConflict, message).exit(),
    }
}

fn print_licenses() -> Result<(), Box<dyn Error>> {
    match io::stdout().write_all(site::licenses()?) {
        // Closed early, as by `kaleidata licenses | head`.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => Ok(result?),
    }
}

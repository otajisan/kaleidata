//! Writes a synthetic CSV to standard output, for measuring large data (#100):
//! `cargo run --release -p kaleidata-cli --example synth -- <rows>`.
//!
//! The same shape and generator as `syntheticCsv` in
//! `apps/web/src/routes/large.svelte.e2e.ts`: a date, two categories, a decimal
//! and an integer, from a fixed linear congruential generator, so that every
//! run writes the same file and no large file is committed.

use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

const REGIONS: [&str; 6] = ["North", "South", "East", "West", "Central", "Islands"];
const PRODUCTS: usize = 20;
/// Rows that share a date.
const ROWS_PER_DAY: u64 = 100;

/// The generator of the e2e test: a float in [0, 1).
struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        f64::from(self.0) / 4_294_967_296.0
    }

    /// An index below `len`.
    fn pick(&mut self, len: usize) -> usize {
        // Truncation is the point: the e2e test floors the product too.
        let index = (self.next() * len as f64) as usize;
        index.min(len - 1)
    }
}

/// The civil date `days` after 1970-01-01 (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    // Both are small: a month and a day of the month.
    (year, month as u32, day as u32)
}

fn write(rows: u64, out: &mut impl Write) -> io::Result<()> {
    // 2020-01-01
    const START: i64 = 18_262;
    let mut random = Lcg(12_345);
    writeln!(out, "date,region,product,price,quantity")?;
    for i in 0..rows {
        let days = START + i64::try_from(i / ROWS_PER_DAY).unwrap_or(i64::MAX - START);
        let (year, month, day) = civil(days);
        let region = REGIONS[random.pick(REGIONS.len())];
        let product = random.pick(PRODUCTS) + 1;
        let price = 100.0 + random.next() * 900.0;
        let quantity = random.pick(50) + 1;
        writeln!(
            out,
            "{year:04}-{month:02}-{day:02},{region},P{product:02},{price:.2},{quantity}"
        )?;
    }
    out.flush()
}

fn main() -> ExitCode {
    let Some(rows) = std::env::args().nth(1).and_then(|arg| arg.parse().ok()) else {
        eprintln!("usage: synth <rows>");
        return ExitCode::FAILURE;
    };
    match write(rows, &mut BufWriter::new(io::stdout().lock())) {
        // Closed early, as by `synth 1000 | head`.
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
        _ => ExitCode::SUCCESS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_civil() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(18_262), (2020, 1, 1));
        assert_eq!(civil(18_262 + 59), (2020, 2, 29));
        assert_eq!(civil(18_262 + 366), (2021, 1, 1));
    }

    #[test]
    fn writes_the_same_rows_every_time() {
        let mut first = Vec::new();
        write(250, &mut first).expect("write");
        let mut second = Vec::new();
        write(250, &mut second).expect("write");
        assert_eq!(first, second);
        let text = String::from_utf8(first).expect("utf-8");
        let lines = text.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), 251);
        assert!(lines[1].starts_with("2020-01-01,"));
        assert!(lines[101].starts_with("2020-01-02,"));
        assert!(lines[250].starts_with("2020-01-03,"));
        let fields = lines[1].split(',').collect::<Vec<_>>();
        assert_eq!(fields.len(), 5);
        assert!(REGIONS.contains(&fields[1]));
    }
}

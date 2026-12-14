//! Command-line interface of kaleidata.
//!
//! For now it only reports the core version; data commands arrive in M5.

fn main() {
    println!("kaleidata {}", kaleidata_core::version());
}

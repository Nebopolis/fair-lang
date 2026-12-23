//! The `fair` command-line tool for the compact `.fair` design language.

#![forbid(unsafe_code)]
#![deny(
    dead_code,
    unreachable_pub,
    unnameable_types,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

/// Command execution and output formatting.
mod app;
/// Command-line declarations and parsed argument types.
mod cli;

fn main() -> std::process::ExitCode {
    app::main()
}

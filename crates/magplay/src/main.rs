//! The `magplay` program: the protocol on standard input and output, joining core and view.
//!
//! Thin, as the rulebook asks (§2): read the switches, start the log, run the loop, and
//! give the exit code (PLAN §4): 0 after `quit` or when the host goes, 1 when MagPlay
//! cannot start, 2 for switches it does not know.

mod protocol;
mod run;

use magplay_core::log::{self, DebugLines};
use std::process::ExitCode;

/// The switches MagPlay knows.
const USAGE: &str = "usage: magplay [--debug] [--headless]";

fn main() -> ExitCode {
    let mut debug = DebugLines::Off;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--debug" => debug = DebugLines::On,
            // The window comes in M1.7; until then MagPlay always runs headless.
            "--headless" => {}
            _ => {
                log::start(None, DebugLines::Off);
                magplay_core::log_error!("unknown switch {arg:?}; {USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    log::start(log::default_folder(), debug);
    magplay_core::log_info!("magplay {} started", env!("CARGO_PKG_VERSION"));
    let lines = match protocol::spawn_reader(std::io::stdin()) {
        Ok(lines) => lines,
        Err(e) => {
            magplay_core::log_error!("cannot start reading the protocol: {e}");
            return ExitCode::from(1);
        }
    };
    let ended = run::run(&lines, &mut protocol::Writer::new());
    magplay_core::log_info!("magplay ended: {}", ended.why());
    ExitCode::SUCCESS
}

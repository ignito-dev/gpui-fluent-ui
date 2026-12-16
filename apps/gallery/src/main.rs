//! The `fluent-gallery` binary. Everything is in the library, so that the
//! reference comparison suite can build the same specimens.

use std::process::ExitCode;

fn main() -> ExitCode {
    fluent_gallery::run()
}

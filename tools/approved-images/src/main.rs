//! `fluent-approved-tool`: the approved-image work that needs no GPUI.
//!
//! It runs where the pictures are not drawn: on `mini`, over the approved
//! atlases and a capture dump a rendering host wrote.
//!
//! ```text
//! fluent-approved-tool verify-store --approved-dir <dir> [--platforms linux,macos,windows]
//! fluent-approved-tool manifest --approved-dir <dir> --platform <plat> --out <manifest.json>
//! fluent-approved-tool compare --approved-dir <dir> --capture-dir <dump> \
//!     --snapshot-out <diffs-dir> [--expect-platform <plat>] [--format libtest|json]
//! fluent-approved-tool approve --approved-dir <dir> --capture-dir <dump> --stage-out <staged-dir> \
//!     [--expect-platform <plat>]
//! ```
//!
//! `verify-store` is `store::whole()` in parallel; `manifest` is what a
//! Hash-Delta capture is matched against; `compare` is the pixel comparison a
//! rendering host would do, and `approve` is the packing and encoding
//! `FLUENT_APPROVE=1` would do, into a staging directory that is never the
//! approved one.
//!
//! Nothing here asks the operating system it runs on which platform the
//! pictures are for: that is in the dump's metadata, and the shell a failure
//! suggests a command for is the target platform's.

mod approve;
mod compare;
mod dump;
mod manifest;
mod verify;

use std::process::ExitCode;

use clap::{Arg, ArgAction, Command};

fn main() -> ExitCode {
    let matches = Command::new("fluent-approved-tool")
        .about("Verify, compare and approve Fluent approved-image atlases without GPUI.")
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(
            Command::new("verify-store")
                .about("Read every approved atlas and check it agrees with its index.")
                .arg(
                    Arg::new("approved-dir")
                        .long("approved-dir")
                        .value_name("DIR")
                        .required(true),
                )
                .arg(
                    Arg::new("platforms")
                        .long("platforms")
                        .value_name("LIST")
                        .help("Comma-separated: linux,macos,windows (the default is all three)."),
                ),
        )
        .subcommand(
            Command::new("manifest")
                .about("Hash every approved case of one platform into a manifest.")
                .arg(
                    Arg::new("approved-dir")
                        .long("approved-dir")
                        .value_name("DIR")
                        .required(true),
                )
                .arg(
                    Arg::new("platform")
                        .long("platform")
                        .value_name("PLAT")
                        .required(true),
                )
                .arg(
                    Arg::new("out")
                        .long("out")
                        .value_name("FILE")
                        .required(true),
                ),
        )
        .subcommand(
            Command::new("compare")
                .about("Compare a capture dump with the approved atlases of its platform.")
                .arg(
                    Arg::new("approved-dir")
                        .long("approved-dir")
                        .value_name("DIR")
                        .required(true),
                )
                .arg(
                    Arg::new("capture-dir")
                        .long("capture-dir")
                        .value_name("DIR")
                        .required(true),
                )
                .arg(
                    Arg::new("snapshot-out")
                        .long("snapshot-out")
                        .value_name("DIR")
                        .required(true),
                )
                .arg(
                    Arg::new("expect-platform")
                        .long("expect-platform")
                        .value_name("PLAT"),
                )
                .arg(
                    Arg::new("format")
                        .long("format")
                        .value_name("FORMAT")
                        .value_parser(["libtest", "json"])
                        .default_value("libtest"),
                ),
        )
        .subcommand(
            Command::new("approve")
                .about("Pack a capture dump into a staged approval; never the approved directory.")
                .arg(
                    Arg::new("approved-dir")
                        .long("approved-dir")
                        .value_name("DIR")
                        .required(true),
                )
                .arg(
                    Arg::new("capture-dir")
                        .long("capture-dir")
                        .value_name("DIR")
                        .required(true),
                )
                .arg(
                    Arg::new("stage-out")
                        .long("stage-out")
                        .value_name("DIR")
                        .required(true),
                )
                .arg(
                    Arg::new("expect-platform")
                        .long("expect-platform")
                        .value_name("PLAT"),
                )
                .arg(
                    Arg::new("allow-machine-mismatch")
                        .long("allow-machine-mismatch")
                        .action(ArgAction::SetTrue),
                ),
        )
        .get_matches();

    let code = match matches.subcommand() {
        Some(("verify-store", args)) => verify::run(args),
        Some(("manifest", args)) => manifest::run(args),
        Some(("compare", args)) => compare::run(args),
        Some(("approve", args)) => approve::run(args),
        _ => 2,
    };
    ExitCode::from(code)
}

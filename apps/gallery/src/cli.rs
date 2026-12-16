//! The gallery's command line.
//!
//! The screenshot harness is written against this, so it is a contract: see
//! [`USAGE`], which is also what `--help` prints.

use gpui_fluent_ui::theme::FluentAppearance;

use crate::brand::{Brand, appearance_from_slug};

pub const USAGE: &str = "\
Usage: fluent-gallery [OPTIONS]

With no options, opens the gallery window.

Options:
  --case <NAME>     Show one specimen alone, for a screenshot. NAME is a case
                    of the reference that --list-cases prints. The
                    window opens at the screen's origin, shrinks to the
                    specimen plus a fixed padding, and then prints one line of
                    JSON to standard output:
                      {\"event\":\"ready\",\"case\":…,\"theme\":…,\"brand\":…,
                       \"scale\":…,\"keyboard_focus\":…,
                       \"window\":{x,y,width,height},
                       \"specimen\":{x,y,width,height}}
                    `window` is in screen coordinates and `specimen` is the
                    control's own box in window coordinates, both in logical
                    pixels. Capture after that line; the window stays open
                    until it is closed or the process is killed.
  --theme <THEME>   light (default), dark or high-contrast.
  --brand <BRAND>   blue (default, Microsoft's ramp), purple or teal.
  --page <PAGE>     Open the gallery on this page: home (the default). A
                    foundation: colour, brand-ramp, elevation, icons, layout,
                    material, motion, shape or typography. A Fluent 2
                    component (button, input, checkbox, dialog, …), a desktop
                    application control (keycap, menubar, documenttabs,
                    commandpalette, …), or a workspace component (charts,
                    dock, editor, virtual-list). An unknown page is refused
                    with the list of every page.
  --backdrop        Open the gallery with the system's material behind the
                    title bar: Mica on Windows 11, the system's blur on
                    macOS. Linux has none and stays solid. The Material page
                    has the same switch.
  --list-cases      Print the name of every case --case accepts, one per line,
                    and exit. Needs no display.
  --all             With --list-cases: print every reference case, as
                    NAME<TAB>supported or NAME<TAB>unsupported<TAB>REASON.
  -h, --help        Print this help.

Exit status: 0 on success; 1 if the window could not be opened; 2 for a
command line that cannot be honoured, including a --case that is unknown or
unsupported.";

/// What the process was asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Open the gallery window, on a named page if one was given.
    Gallery { page: Option<String> },
    /// Show one case alone.
    Case(String),
    /// Print case names and exit.
    ListCases { all: bool },
    /// Print the usage and exit.
    Help,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Args {
    pub command: Command,
    pub appearance: FluentAppearance,
    pub brand: Brand,
    /// Whether the window opens over the system's backdrop.
    pub backdrop: bool,
}

/// Parses the arguments after the program name.
///
/// A value may follow its option as the next argument or after `=`.
pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut case = None;
    let mut page = None;
    let mut list = false;
    let mut all = false;
    let mut help = false;
    let mut backdrop = false;
    let mut appearance = FluentAppearance::default();
    let mut brand = Brand::default();

    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let (option, inline) = match argument.split_once('=') {
            Some((option, value)) => (option.to_string(), Some(value.to_string())),
            None => (argument, None),
        };
        let mut value = |option: &str| {
            inline
                .clone()
                .or_else(|| arguments.next())
                .ok_or_else(|| format!("{option} needs a value"))
        };
        match option.as_str() {
            "--case" => case = Some(value("--case")?),
            "--page" => page = Some(value("--page")?),
            "--theme" => {
                let name = value("--theme")?;
                appearance = appearance_from_slug(&name).ok_or_else(|| {
                    format!("unknown theme `{name}`: expected light, dark or high-contrast")
                })?;
            }
            "--brand" => {
                let name = value("--brand")?;
                brand = Brand::from_slug(&name).ok_or_else(|| {
                    format!("unknown brand `{name}`: expected blue, purple or teal")
                })?;
            }
            "--list-cases" => list = true,
            "--all" => all = true,
            "--backdrop" => backdrop = true,
            "-h" | "--help" => help = true,
            other => return Err(format!("unknown option `{other}`")),
        }
    }

    let command = if help {
        Command::Help
    } else if list {
        Command::ListCases { all }
    } else if all {
        return Err("--all only applies to --list-cases".to_string());
    } else if let Some(case) = case {
        if page.is_some() {
            return Err("--case and --page cannot be combined".to_string());
        }
        if backdrop {
            return Err("--backdrop only applies to the gallery window".to_string());
        }
        Command::Case(case)
    } else {
        Command::Gallery { page }
    };
    Ok(Args {
        command,
        appearance,
        brand,
        backdrop,
    })
}

#[cfg(test)]
mod tests {
    use gpui_fluent_ui::theme::FluentAppearance;

    use super::{Args, Command, parse};
    use crate::brand::Brand;

    fn parsed(arguments: &[&str]) -> Result<Args, String> {
        parse(arguments.iter().map(|argument| argument.to_string()))
    }

    #[test]
    fn no_arguments_open_the_gallery_in_the_default_theme() {
        assert_eq!(
            parsed(&[]),
            Ok(Args {
                command: Command::Gallery { page: None },
                appearance: FluentAppearance::Light,
                brand: Brand::Blue,
                backdrop: false,
            })
        );
    }

    #[test]
    fn the_backdrop_is_for_the_gallery_window() {
        assert!(parsed(&["--backdrop"]).is_ok_and(|args| args.backdrop));
        assert!(parsed(&["--page", "material", "--backdrop"]).is_ok_and(|args| args.backdrop));
        assert!(parsed(&["--case", "button/primary/medium/rest", "--backdrop"]).is_err());
    }

    #[test]
    fn a_case_takes_its_value_from_the_next_argument_or_after_an_equals_sign() {
        let separate = parsed(&["--case", "button/primary/medium/rest", "--theme", "dark"]);
        let inline = parsed(&["--theme=dark", "--case=button/primary/medium/rest"]);
        assert_eq!(separate, inline);
        let args = separate.expect("a valid command line");
        assert_eq!(
            args.command,
            Command::Case("button/primary/medium/rest".to_string())
        );
        assert_eq!(args.appearance, FluentAppearance::Dark);
    }

    #[test]
    fn every_theme_and_brand_name_is_accepted() {
        for (name, appearance) in [
            ("light", FluentAppearance::Light),
            ("dark", FluentAppearance::Dark),
            ("high-contrast", FluentAppearance::HighContrast),
        ] {
            assert_eq!(
                parsed(&["--theme", name]).map(|a| a.appearance),
                Ok(appearance)
            );
        }
        for brand in Brand::ALL {
            assert_eq!(
                parsed(&["--brand", brand.slug()]).map(|a| a.brand),
                Ok(*brand)
            );
        }
    }

    #[test]
    fn listing_cases_wins_over_showing_one() {
        assert_eq!(
            parsed(&["--list-cases"]).map(|a| a.command),
            Ok(Command::ListCases { all: false })
        );
        assert_eq!(
            parsed(&["--list-cases", "--all"]).map(|a| a.command),
            Ok(Command::ListCases { all: true })
        );
    }

    #[test]
    fn a_command_line_that_cannot_be_honoured_is_an_error() {
        assert!(parsed(&["--theme", "sepia"]).is_err());
        assert!(parsed(&["--brand", "red"]).is_err());
        assert!(parsed(&["--case"]).is_err());
        assert!(parsed(&["--all"]).is_err());
        assert!(parsed(&["--case", "a/b", "--page", "button"]).is_err());
        assert!(parsed(&["--frobnicate"]).is_err());
    }
}

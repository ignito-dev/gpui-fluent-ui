//! A test runner for test targets that capture, in place of the standard one.
//!
//! The standard test harness runs every `#[test]` on a thread it spawns, even
//! with `--test-threads=1`. On macOS GPUI's platform can only be created on
//! the process's main thread, so a `#[test]` that starts a [`Harness`] panics
//! there. A test target that captures therefore sets `harness = false` in its
//! `Cargo.toml` and hands its tests to [`run`] from its own `main`, which is
//! on the main thread.
//!
//! [`run`] keeps what the standard harness gives a developer:
//!
//! - **Filters.** Every argument that is not a flag is a filter, and a test
//!   runs when its name contains any of them: `cargo test -p <crate> --test
//!   <target> -- <part of a name>`. `--exact` matches whole names, `--skip
//!   <part>` leaves tests out, and `--list` prints the names without running
//!   anything.
//! - **Output.** One `test <name> ... ok` or `FAILED` line per test, the
//!   failures' messages after the run, then a `test result:` line.
//! - **Exit status.** 101 when a test failed, like the standard harness.
//!
//! Where a platform allows it, tests run on several threads at once:
//! `--test-threads=<n>` or `RUST_TEST_THREADS` sets how many, and by default
//! it is one per available core. One thread means the calling thread. On
//! macOS it is always the calling thread, whatever was asked for.
//!
//! GPUI has no headless renderer on Windows. A test that asks for GPUI's own
//! ([`Test::new`]) is not run there: [`run`] says so and counts it as
//! ignored, and the process exits successfully. A test that captures through
//! whichever offscreen renderer the platform has, GPUI's or on Windows this
//! crate's Direct3D one ([`Test::offscreen`]), runs on all three, and is
//! ignored the same way only where nothing can be captured at all: a Windows
//! process in session 0, which is what SSH and services give. Every target
//! in the workspace asks for the second, [`capture_tests!`] included: all of
//! them were run on a Windows desktop and pass there.
//!
//! [`Harness`]: crate::Harness
//! [`capture_tests!`]: crate::capture_tests!

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::sync::{Mutex, Once};
use std::time::Instant;

/// What a test runs: it fails by returning an error, or by panicking.
type Body<S> = Box<dyn FnOnce(&mut S) -> Result<(), String> + Send>;

/// One test: a name and what to run.
///
/// `S` is what a thread running tests keeps between them — a [`Harness`], so
/// that hundreds of captures do not each start a headless app — and is `()`
/// for tests that keep nothing.
///
/// [`Harness`]: crate::Harness
pub struct Test<S = ()> {
    name: String,
    needs: Needs,
    skip_reason: Option<String>,
    run: Body<S>,
}

/// What a test has to have to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    /// Nothing: it captures nothing.
    Nothing,
    /// GPUI's own headless renderer, which Linux and macOS have.
    HeadlessRenderer,
    /// An offscreen renderer: GPUI's own, or on Windows this crate's.
    OffscreenRenderer,
}

impl<S> Test<S> {
    /// A test that captures, and so needs GPUI's headless renderer.
    ///
    /// The test fails when `run` returns an error or panics.
    pub fn new(
        name: impl Into<String>,
        run: impl FnOnce(&mut S) -> Result<(), String> + Send + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            needs: Needs::HeadlessRenderer,
            skip_reason: None,
            run: Box::new(run),
        }
    }

    /// A test that captures through whichever offscreen renderer the
    /// platform has: GPUI's own on Linux and macOS, and on Windows this
    /// crate's, which draws with GPUI's Direct3D renderer.
    ///
    /// It runs on all three. [`Test::new`] is the same test left out on
    /// Windows, for one that has not been run there yet.
    pub fn offscreen(
        name: impl Into<String>,
        run: impl FnOnce(&mut S) -> Result<(), String> + Send + 'static,
    ) -> Self {
        Self {
            needs: Needs::OffscreenRenderer,
            ..Self::new(name, run)
        }
    }

    /// A test that runs on every platform: it captures nothing.
    pub fn plain(
        name: impl Into<String>,
        run: impl FnOnce(&mut S) -> Result<(), String> + Send + 'static,
    ) -> Self {
        Self {
            needs: Needs::Nothing,
            ..Self::new(name, run)
        }
    }

    /// Marks this test to be skipped (counted as ignored) with `reason`.
    ///
    /// `--list` still lists the test; running it prints `reason` once for all
    /// tests that share it and does not execute the test body.
    pub fn skip(mut self, reason: impl Into<String>) -> Self {
        self.skip_reason = Some(reason.into());
        self
    }
}

/// The tests of a target written as plain functions that panic on failure,
/// named after the functions.
///
/// ```ignore
/// fn main() -> std::process::ExitCode {
///     fluent_snapshot::runner::main(fluent_snapshot::capture_tests![
///         the_crop_is_the_measured_box,
///         the_same_spec_gives_the_same_bytes,
///     ])
/// }
/// ```
#[macro_export]
macro_rules! capture_tests {
    ($($test:ident),* $(,)?) => {
        vec![$(
            $crate::runner::Test::offscreen(stringify!($test), |_: &mut ()| {
                $test();
                Ok(())
            })
        ),*]
    };
}

/// What a run came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub passed: usize,
    pub failed: usize,
    /// Tests not run because the platform has no headless renderer.
    pub ignored: usize,
    pub filtered_out: usize,
}

impl Summary {
    /// The process's exit status: success unless a test failed.
    pub fn exit_code(&self) -> ExitCode {
        if self.failed == 0 {
            ExitCode::SUCCESS
        } else {
            // What the standard harness exits with.
            ExitCode::from(101)
        }
    }
}

/// What the command line asked for, in the standard harness's own terms.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Options {
    filters: Vec<String>,
    skips: Vec<String>,
    exact: bool,
    list: bool,
    threads: Option<usize>,
}

impl Options {
    fn parse(arguments: impl IntoIterator<Item = String>) -> Self {
        let mut options = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let (flag, inline) = match argument.split_once('=') {
                Some((flag, value)) if flag.starts_with("--") => {
                    (flag.to_string(), Some(value.to_string()))
                }
                _ => (argument.clone(), None),
            };
            let value = |arguments: &mut dyn Iterator<Item = String>| {
                inline.clone().or_else(|| arguments.next())
            };
            match flag.as_str() {
                "--exact" => options.exact = true,
                "--list" => options.list = true,
                "--skip" => options.skips.extend(value(&mut arguments)),
                "--test-threads" => {
                    options.threads = value(&mut arguments).and_then(|count| count.parse().ok());
                }
                // Flags of the standard harness that take a value and mean
                // nothing here.
                "--color" | "--format" | "--logfile" | "--report-time" | "-Z" => {
                    value(&mut arguments);
                }
                // Every other flag is one of the standard harness's switches:
                // `--nocapture`, `--quiet`, `--show-output` and the like.
                // Nothing is captured here, so there is nothing to switch.
                flag if flag.starts_with('-') => {}
                _ => options.filters.push(argument),
            }
        }
        options
    }

    fn from_environment() -> Self {
        let mut options = Self::parse(std::env::args().skip(1));
        if options.threads.is_none() {
            options.threads = std::env::var("RUST_TEST_THREADS")
                .ok()
                .and_then(|count| count.parse().ok());
        }
        options
    }

    fn selects(&self, name: &str) -> bool {
        let matches = |pattern: &String| {
            if self.exact {
                name == pattern
            } else {
                name.contains(pattern.as_str())
            }
        };
        (self.filters.is_empty() || self.filters.iter().any(matches))
            && !self.skips.iter().any(matches)
    }
}

/// What the platform a run is on allows.
#[derive(Clone, Copy, Debug)]
struct Platform {
    /// Whether GPUI can render without a window here. It cannot on Windows,
    /// where a test that needs it is counted as ignored instead of run.
    has_headless_renderer: bool,
    /// Why nothing can be captured here even through this crate's own
    /// renderer, where that is so: a Windows process in session 0.
    cannot_capture: Option<&'static str>,
    /// Whether everything must stay on the thread that called the runner. On
    /// macOS GPUI's platform can only be created on the process's main
    /// thread, so no test may run on another.
    main_thread_only: bool,
}

impl Platform {
    fn current() -> Self {
        Self {
            has_headless_renderer: !cfg!(target_os = "windows"),
            cannot_capture: crate::cannot_capture(),
            main_thread_only: cfg!(target_os = "macos"),
        }
    }

    /// How many threads may run tests at once.
    fn threads(self, requested: Option<usize>) -> usize {
        if self.main_thread_only {
            return 1;
        }
        requested
            .or_else(|| std::thread::available_parallelism().ok().map(usize::from))
            .unwrap_or(1)
            .max(1)
    }
}

thread_local! {
    /// Whether this thread is inside a test of a run.
    static RUNNING: Cell<bool> = const { Cell::new(false) };
    /// The message of the panic this thread is unwinding from.
    static PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Keeps the message and place of a panic inside a test for the failure
/// report, instead of printing it in the middle of the run. A panic anywhere
/// else is reported as it always was.
fn keep_panic_messages() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if RUNNING.with(Cell::get) {
                PANIC.with(|panic| *panic.borrow_mut() = Some(info.to_string()));
            } else {
                previous(info);
            }
        }));
    });
}

/// How a test that did not pass ended.
enum Failure {
    /// It returned an error. Whatever it kept is as it left it, in order.
    Returned(String),
    /// It panicked, part of the way through whatever it was doing to what it
    /// kept.
    Panicked(String),
}

/// Runs one test, turning a panic into the failure it is.
fn run_one<S>(test: Test<S>, state: &mut S) -> Result<(), Failure> {
    RUNNING.with(|running| running.set(true));
    let outcome = catch_unwind(AssertUnwindSafe(|| (test.run)(state)));
    RUNNING.with(|running| running.set(false));
    match outcome {
        Ok(result) => result.map_err(Failure::Returned),
        Err(payload) => Err(Failure::Panicked(
            PANIC
                .with(|panic| panic.borrow_mut().take())
                .unwrap_or_else(|| {
                    payload
                        .downcast_ref::<&str>()
                        .map(|message| message.to_string())
                        .or_else(|| payload.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "the test panicked".to_string())
                }),
        )),
    }
}

/// Runs stateless tests with the process's arguments and returns its exit
/// status: the whole `main` of a target whose tests keep nothing between
/// them.
pub fn main(tests: Vec<Test>) -> ExitCode {
    run(tests, || ()).exit_code()
}

/// Runs `tests` as the process's arguments ask, printing as the standard
/// harness does, and returns the counts.
///
/// `state` makes what a thread keeps between its tests. It is called on the
/// thread that will use the value, once to begin with and again after a test
/// panics, since a panic can leave the value half-changed.
///
/// A test the filters leave out is dropped before any test runs, and each of
/// the others when it has run, with whatever its body owned. So a body can
/// own something that stands for its test being still to come: the approved
/// images count their cases that way, to know a component's last.
pub fn run<S>(tests: Vec<Test<S>>, state: impl Fn() -> S + Sync) -> Summary {
    run_with(
        Options::from_environment(),
        Platform::current(),
        tests,
        state,
    )
}

fn run_with<S>(
    options: Options,
    platform: Platform,
    tests: Vec<Test<S>>,
    state: impl Fn() -> S + Sync,
) -> Summary {
    let total = tests.len();
    let selected: Vec<Test<S>> = tests
        .into_iter()
        .filter(|test| options.selects(&test.name))
        .collect();
    let filtered_out = total - selected.len();

    if options.list {
        for test in &selected {
            println!("{}: test", test.name);
        }
        println!("\n{} tests, 0 benchmarks", selected.len());
        return Summary {
            passed: 0,
            failed: 0,
            ignored: 0,
            filtered_out,
        };
    }

    let (runnable, ignored): (Vec<Test<S>>, Vec<Test<S>>) =
        selected.into_iter().partition(|test| {
            test.skip_reason.is_none()
                && match test.needs {
                    Needs::Nothing => true,
                    Needs::HeadlessRenderer => platform.has_headless_renderer,
                    Needs::OffscreenRenderer => platform.cannot_capture.is_none(),
                }
        });
    println!("\nrunning {} tests", runnable.len() + ignored.len());
    let mut custom_skips: Vec<(String, usize)> = Vec::new();
    let mut without_gpui = 0usize;
    let mut without_capture = 0usize;
    for test in &ignored {
        if let Some(reason) = &test.skip_reason {
            if let Some((_, count)) = custom_skips.iter_mut().find(|(r, _)| r == reason) {
                *count += 1;
            } else {
                custom_skips.push((reason.clone(), 1));
            }
        } else if test.needs == Needs::HeadlessRenderer {
            without_gpui += 1;
        } else {
            without_capture += 1;
        }
    }
    for (reason, count) in custom_skips {
        println!("skipped: {count} tests: {reason}");
    }
    if without_gpui > 0 {
        println!(
            "skipped: {without_gpui} tests capture through GPUI's headless renderer, which this \
             platform does not have"
        );
    }
    if let Some(reason) = platform.cannot_capture
        && without_capture > 0
    {
        println!(
            "skipped: {without_capture} tests capture off screen, and nothing can be captured here. {reason}"
        );
    }
    let ignored_count = ignored.len();
    drop(ignored);

    keep_panic_messages();
    let started = Instant::now();
    let queue = Mutex::new(runnable.into_iter().collect::<VecDeque<_>>());
    let failures: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    let passed = Mutex::new(0usize);
    let work = || {
        let mut kept = state();
        loop {
            let next = queue
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .pop_front();
            let Some(test) = next else {
                break;
            };
            let name = test.name.clone();
            match run_one(test, &mut kept) {
                Ok(()) => {
                    println!("test {name} ... ok");
                    *passed
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) += 1;
                }
                Err(failure) => {
                    println!("test {name} ... FAILED");
                    let message = match failure {
                        Failure::Returned(message) => message,
                        Failure::Panicked(message) => {
                            // A panic unwound out of the middle of something,
                            // so what the thread kept is not to be trusted. A
                            // returned failure is a finding: the state is
                            // whole, and making it again costs a headless
                            // app's start for every mismatching case.
                            kept = state();
                            message
                        }
                    };
                    failures
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .push((name, message));
                }
            }
        }
    };

    let pending = queue
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .len();
    let threads = platform.threads(options.threads).min(pending.max(1));
    if threads <= 1 {
        work();
    } else {
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(work);
            }
        });
    }

    let mut failures = failures
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    failures.sort();
    let summary = Summary {
        passed: passed
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
        failed: failures.len(),
        ignored: ignored_count,
        filtered_out,
    };

    if !failures.is_empty() {
        println!("\nfailures:\n");
        for (name, message) in &failures {
            println!("---- {name} ----\n{message}\n");
        }
        println!("failures:");
        for (name, _) in &failures {
            println!("    {name}");
        }
    }
    println!(
        "\ntest result: {}. {} passed; {} failed; {} ignored; 0 measured; {} filtered out; \
         finished in {:.2}s\n",
        if summary.failed == 0 { "ok" } else { "FAILED" },
        summary.passed,
        summary.failed,
        summary.ignored,
        summary.filtered_out,
        started.elapsed().as_secs_f32()
    );
    summary
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn options(arguments: &[&str]) -> Options {
        Options::parse(arguments.iter().map(|argument| argument.to_string()))
    }

    #[test]
    fn arguments_that_are_not_flags_are_filters() {
        let parsed = options(&["light/button", "--nocapture", "dialog", "-q"]);
        assert_eq!(parsed.filters, ["light/button", "dialog"]);
        assert!(parsed.selects("light/button/primary/medium/rest"));
        assert!(parsed.selects("dark/dialog/modal/title"));
        assert!(!parsed.selects("dark/input/outline/medium/value/rest"));
    }

    #[test]
    fn no_filter_selects_everything() {
        assert!(options(&[]).selects("anything"));
    }

    #[test]
    fn exact_matches_whole_names_and_skip_leaves_tests_out() {
        let exact = options(&["--exact", "light/dialog/modal/title"]);
        assert!(exact.selects("light/dialog/modal/title"));
        assert!(!exact.selects("light/dialog/modal/title-bar"));

        let skipping = options(&["button", "--skip", "focus", "--skip=hover"]);
        assert!(skipping.selects("light/button/primary/medium/rest"));
        assert!(!skipping.selects("light/button/primary/medium/focus"));
        assert!(!skipping.selects("light/button/primary/medium/hover"));
    }

    #[test]
    fn thread_count_is_read_in_both_spellings_and_valued_flags_take_their_value() {
        assert_eq!(options(&["--test-threads=3"]).threads, Some(3));
        assert_eq!(options(&["--test-threads", "2"]).threads, Some(2));
        // The value of a flag that means nothing here is not a filter.
        assert!(
            options(&["--color", "always", "--format=pretty"])
                .filters
                .is_empty()
        );
    }

    /// Linux: a headless renderer, and tests on as many threads as asked for.
    const THREADED: Platform = Platform {
        has_headless_renderer: true,
        cannot_capture: None,
        main_thread_only: false,
    };
    /// macOS: a headless renderer, and everything on the calling thread.
    const MAIN_THREAD_ONLY: Platform = Platform {
        has_headless_renderer: true,
        cannot_capture: None,
        main_thread_only: true,
    };
    /// Windows, on a desktop: no headless renderer of GPUI's.
    const NO_RENDERER: Platform = Platform {
        has_headless_renderer: false,
        cannot_capture: None,
        main_thread_only: false,
    };
    /// Windows, in session 0: nothing can be captured at all.
    const NO_CAPTURE: Platform = Platform {
        has_headless_renderer: false,
        cannot_capture: Some("no session"),
        main_thread_only: false,
    };

    /// Runs on the calling thread, so the counts do not depend on the
    /// platform the tests themselves run on.
    fn run_inline<S>(
        arguments: &[&str],
        tests: Vec<Test<S>>,
        state: impl Fn() -> S + Sync,
    ) -> Summary {
        run_with(options(arguments), MAIN_THREAD_ONLY, tests, state)
    }

    /// Runs eight capturing tests and reports the threads they and their
    /// state were on.
    fn threads_used(platform: Platform, arguments: &[&str]) -> Vec<std::thread::ThreadId> {
        let used = Arc::new(Mutex::new(Vec::new()));
        let tests = (0..8)
            .map(|index| {
                let used = used.clone();
                Test::new(format!("capture_{index}"), move |_: &mut ()| {
                    used.lock().unwrap().push(std::thread::current().id());
                    Ok(())
                })
            })
            .collect();
        let summary = run_with(options(arguments), platform, tests, || {
            used.lock().unwrap().push(std::thread::current().id());
        });
        assert_eq!((summary.passed, summary.failed, summary.ignored), (8, 0, 0));
        used.lock().unwrap().clone()
    }

    #[test]
    fn where_the_platform_needs_the_main_thread_nothing_leaves_the_calling_thread() {
        let here = std::thread::current().id();
        // Asking for threads does not get them: this is macOS.
        let used = threads_used(MAIN_THREAD_ONLY, &["--test-threads=8"]);
        assert!(used.iter().all(|thread| *thread == here), "{used:?}");
        // One state for the run and eight tests.
        assert_eq!(used.len(), 9);
    }

    #[test]
    fn one_test_thread_is_the_calling_thread_on_any_platform() {
        let here = std::thread::current().id();
        let used = threads_used(THREADED, &["--test-threads=1"]);
        assert!(used.iter().all(|thread| *thread == here), "{used:?}");
    }

    #[test]
    fn several_test_threads_are_threads_of_their_own() {
        let here = std::thread::current().id();
        let used = threads_used(THREADED, &["--test-threads=2"]);
        assert!(used.iter().all(|thread| *thread != here), "{used:?}");
    }

    #[test]
    fn without_a_headless_renderer_capturing_tests_are_ignored_and_the_run_passes() {
        let captured = Arc::new(AtomicUsize::new(0));
        let states = AtomicUsize::new(0);
        let capturing = |name: &str| {
            let captured = captured.clone();
            Test::new(name, move |_: &mut ()| {
                captured.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        };
        let summary = run_with(
            options(&[]),
            NO_RENDERER,
            vec![
                capturing("light/button/primary/medium/rest"),
                Test::plain("the_list_is_well_formed", |_: &mut ()| Ok(())),
                capturing("dark/dialog/modal/title"),
            ],
            || {
                states.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert_eq!(captured.load(Ordering::SeqCst), 0, "a capturing test ran");
        assert_eq!(
            summary,
            Summary {
                passed: 1,
                failed: 0,
                ignored: 2,
                filtered_out: 0
            }
        );
        assert_eq!(
            format!("{:?}", summary.exit_code()),
            format!("{:?}", ExitCode::SUCCESS)
        );

        // With nothing but capturing tests the run is empty, and still passes.
        let summary = run_with(
            options(&[]),
            NO_RENDERER,
            vec![capturing("light/button/primary/medium/rest")],
            || (),
        );
        assert_eq!((summary.passed, summary.failed, summary.ignored), (0, 0, 1));
        assert_eq!(
            format!("{:?}", summary.exit_code()),
            format!("{:?}", ExitCode::SUCCESS)
        );
    }

    #[test]
    fn a_test_for_any_offscreen_renderer_runs_where_gpui_has_none_unless_nothing_can_capture() {
        let run = |platform: Platform| {
            let ran = Arc::new(Mutex::new(Vec::new()));
            let test = |name: &'static str, offscreen: bool| {
                let ran = ran.clone();
                let body = move |_: &mut ()| {
                    ran.lock().unwrap().push(name);
                    Ok(())
                };
                if offscreen {
                    Test::offscreen(name, body)
                } else {
                    Test::new(name, body)
                }
            };
            let summary = run_with(
                options(&["--test-threads=1"]),
                platform,
                vec![test("gpui_only", false), test("any_renderer", true)],
                || (),
            );
            let ran = ran.lock().unwrap().clone();
            (ran, summary.passed, summary.ignored, summary.failed)
        };
        // Linux and macOS: both run.
        assert_eq!(run(THREADED), (vec!["gpui_only", "any_renderer"], 2, 0, 0));
        // Windows, on a desktop: the one that asked for any renderer runs.
        assert_eq!(run(NO_RENDERER), (vec!["any_renderer"], 1, 1, 0));
        // Windows, in session 0: neither runs, and neither fails.
        assert_eq!(run(NO_CAPTURE), (vec![], 0, 2, 0));
    }

    #[test]
    fn failures_and_panics_are_counted_and_do_not_stop_the_run() {
        let summary = run_inline(
            &[],
            vec![
                Test::plain("passes", |_: &mut ()| Ok(())),
                Test::plain("fails", |_: &mut ()| Err("a difference".to_string())),
                Test::plain("panics", |_: &mut ()| panic!("an assertion")),
                Test::plain("passes_after", |_: &mut ()| Ok(())),
            ],
            || (),
        );
        assert_eq!(
            summary,
            Summary {
                passed: 2,
                failed: 2,
                ignored: 0,
                filtered_out: 0
            }
        );
        assert_ne!(
            format!("{:?}", summary.exit_code()),
            format!("{:?}", ExitCode::SUCCESS)
        );
    }

    #[test]
    fn a_filter_runs_only_what_it_names() {
        let ran = Arc::new(AtomicUsize::new(0));
        let test = |name: &str| {
            let ran = ran.clone();
            Test::plain(name, move |_: &mut ()| {
                ran.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        };
        let summary = run_inline(
            &["light/"],
            vec![test("light/one"), test("dark/one"), test("light/two")],
            || (),
        );
        assert_eq!(ran.load(Ordering::SeqCst), 2);
        assert_eq!((summary.passed, summary.filtered_out), (2, 1));
    }

    #[test]
    fn a_thread_keeps_its_state_between_tests_and_gets_a_new_one_after_a_panic() {
        let made = AtomicUsize::new(0);
        let summary = run_inline(
            &[],
            vec![
                Test::plain("first", |count: &mut usize| {
                    *count += 1;
                    Ok(())
                }),
                Test::plain("second", |count: &mut usize| {
                    (*count == 1)
                        .then_some(())
                        .ok_or("the state was not kept".to_string())
                }),
                // A failure that is returned is a finding, not damage.
                Test::plain("finds_a_difference", |count: &mut usize| {
                    *count += 1;
                    Err("a difference".to_string())
                }),
                Test::plain("after_a_difference", |count: &mut usize| {
                    (*count == 2)
                        .then_some(())
                        .ok_or("the state was replaced after a returned failure".to_string())
                }),
                Test::plain("third", |_: &mut usize| panic!("half-changed")),
                Test::plain("fourth", |count: &mut usize| {
                    (*count == 0)
                        .then_some(())
                        .ok_or("the state was not replaced".to_string())
                }),
            ],
            || {
                made.fetch_add(1, Ordering::SeqCst);
                0usize
            },
        );
        assert_eq!((summary.passed, summary.failed), (4, 2));
        assert_eq!(made.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_test_left_out_is_dropped_before_any_runs_and_the_others_as_each_has_run() {
        /// What a test's body owns, counted when it is dropped.
        struct Owned(Arc<AtomicUsize>);
        impl Drop for Owned {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let dropped = Arc::new(AtomicUsize::new(0));
        // A test that passes when `already` tests have been dropped by the
        // time it runs.
        let test = |name: &str, already: usize| {
            let owned = Owned(dropped.clone());
            Test::plain(name, move |_: &mut ()| {
                let dropped = owned.0.load(Ordering::SeqCst);
                (dropped == already)
                    .then_some(())
                    .ok_or(format!("{dropped} tests were dropped, not {already}"))
            })
        };
        let summary = run_inline(
            &["light/"],
            vec![
                test("dark/one", 0),
                // The two the filter leaves out are gone.
                test("light/one", 2),
                test("dark/two", 0),
                // And the one that ran before this.
                test("light/two", 3),
            ],
            || (),
        );
        assert_eq!((summary.passed, summary.failed), (2, 0));
        assert_eq!(dropped.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn listing_runs_nothing() {
        let summary = run_inline(
            &["--list"],
            vec![Test::plain("never", |_: &mut ()| panic!("it ran"))],
            || (),
        );
        assert_eq!((summary.passed, summary.failed), (0, 0));
    }

    #[test]
    fn skipped_tests_are_ignored_and_still_listed() {
        let ran = Arc::new(AtomicUsize::new(0));
        let skipped_ran = ran.clone();
        let summary = run_inline(
            &[],
            vec![
                Test::plain("runs", |_: &mut ()| Ok(())),
                Test::plain("skipped_one", move |_: &mut ()| {
                    skipped_ran.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
                .skip("missing companion data"),
            ],
            || (),
        );
        assert_eq!(ran.load(Ordering::SeqCst), 0);
        assert_eq!(
            summary,
            Summary {
                passed: 1,
                failed: 0,
                ignored: 1,
                filtered_out: 0,
            }
        );

        let listed = run_inline(
            &["--list"],
            vec![
                Test::plain("skipped_one", |_: &mut ()| panic!("it ran"))
                    .skip("missing companion data"),
            ],
            || (),
        );
        assert_eq!((listed.passed, listed.failed, listed.ignored), (0, 0, 0));
    }
}

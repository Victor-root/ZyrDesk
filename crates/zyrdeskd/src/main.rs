//! The ZyrDesk service.
//!
//! The same executable serves in several ways. Started by Windows with
//! its reserved argument, it becomes the service. Started by the service
//! with another, it becomes the engine of one session, or runs one short
//! errand in the session that owns the screen. Started by hand, it serves
//! to install, start, stop or remove the service.
//!
//! This program only assembles. What the service does is `zyr_service`'s,
//! the engine is `zyr_host`'s, and what is left here is how Windows starts
//! the one and the service starts the other.

#[cfg(windows)]
mod service;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use zyr_proto::log::Log;
use zyr_service::StartedFor;

#[derive(Parser)]
#[command(
    name = "zyrdeskd",
    version = zyr_proto::PRODUCT_VERSION,
    about = "ZyrDesk service",
    long_about = "ZyrDesk service.\n\n\
                  It makes this computer reachable from elsewhere, even \
                  before anyone has logged into Windows. Installing and \
                  removing it require administrator rights."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Registers the service and starts it, in one go
    Setup,
    /// Takes over the identity and the settings of the copy of ZyrDesk
    /// Windows starts now, when this one never ran
    MoveIn,
    /// Registers the service with Windows, started automatically
    Install,
    /// Removes the service
    Uninstall,
    /// Starts the service
    Start,
    /// Stops the service
    Stop,
    /// Shows the state of the service
    Status,
}

fn main() -> ExitCode {
    // Windows starts the service with a reserved argument clap has no
    // business knowing about: it is a signal, not a command.
    #[cfg(windows)]
    if std::env::args().any(|a| a == service::SERVICE_ARGUMENT) {
        return match service::hand_over_to_windows() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => failure("the service could not start", e),
        };
    }

    // And the service starts this program again, in the session that owns
    // the screen, for what it cannot do from its own: to be the engine of
    // one session, or to run an errand there. Nobody types these either,
    // and why each has to be done over there is said beside its argument,
    // in `zyr_service`.
    if let Some(started_for) = zyr_service::started_for() {
        return match started_for {
            // With the system's own account, it films, encodes and plays
            // what the far computer types, over the link the service named.
            StartedFor::Serving(link) => {
                let journal = zyr_proto::paths::logs_dir().join("engine.log");
                match Log::open_apart(&journal) {
                    Ok(log) => {
                        say_what_fells_it(&journal, "engine");
                        let ended = zyr_host::serve(&link, log.clone());
                        log.settle();
                        ended
                    }
                    // Nothing to say it in: the console, which the service
                    // has pointed at a file of its own, is all that is left.
                    Err(e) => failure("the engine could not open its journal", e),
                }
            }
            StartedFor::Speakers(quiet) => {
                ExitCode::from(zyr_service::move_the_speakers(quiet) as u8)
            }
            StartedFor::Locking => {
                if zyr_system::lock_this_desktop() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            StartedFor::Desk(asked) => {
                zyr_service::do_this_to_the_desk(asked);
                ExitCode::SUCCESS
            }
            StartedFor::FollowingThePointer => zyr_service::follow_the_pointer_here(),
            StartedFor::CarryingTheClipboard => {
                zyr_service::carry_the_clipboard_here();
                ExitCode::SUCCESS
            }
        };
    }

    match Cli::parse().command {
        Some(command) => run(command),
        None => {
            eprintln!("This program is the ZyrDesk service.");
            eprintln!("Run « zyrdeskd --help » to see what it can do.");
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn run(command: Command) -> ExitCode {
    match command {
        // Asked for by the interface, through an elevation that shows no
        // console: whatever happens is written down as well as said, or
        // a failure here would leave nothing at all behind.
        Command::Setup => match service::set_up() {
            Ok(_) => {
                noted("service installed and started from the interface");
                println!("Service installed and started.");
                ExitCode::SUCCESS
            }
            Err(e) => {
                let reason = with_causes(&*e);
                noted(&format!("service could not be set up: {reason}"));
                failure("setting up the service", reason)
            }
        },
        Command::MoveIn => {
            let Some(command) = service::registered_at() else {
                println!("No other copy of ZyrDesk on this computer.");
                return ExitCode::SUCCESS;
            };
            match zyr_service::move_in(&command, &zyr_proto::paths::data_dir()) {
                Ok(moved) => {
                    let said = match moved {
                        zyr_service::MovedIn::From { data, files } => {
                            format!("{files} files taken over from {}", data.display())
                        }
                        zyr_service::MovedIn::Nothing => "nothing to take over".to_string(),
                        zyr_service::MovedIn::AlreadyAtHome => {
                            "this copy already has its own identity and settings".to_string()
                        }
                    };
                    noted(&said);
                    println!("{said}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    noted(&format!("the other copy could not be taken over: {e}"));
                    failure("taking over the other copy", e)
                }
            }
        }
        Command::Install => match service::install() {
            Ok(service::Installed::Registered) => {
                println!("Service installed. It is waiting to be started.");
                println!("  To start it right away: zyrdeskd start");
                ExitCode::SUCCESS
            }
            Ok(service::Installed::Updated) => {
                println!("Service already installed, its configuration has been updated.");
                println!("  It now points to this program.");
                println!("  If it was running, restart it: zyrdeskd stop then zyrdeskd start");
                ExitCode::SUCCESS
            }
            Err(e) => failure("installing the service", with_causes(&*e)),
        },
        Command::Uninstall => match service::uninstall() {
            Ok(()) => {
                println!("Service removed.");
                ExitCode::SUCCESS
            }
            Err(e) => absent_or(&e, "removing the service"),
        },
        Command::Start => match service::start() {
            Ok(()) => {
                println!("Service started.");
                ExitCode::SUCCESS
            }
            Err(e) => absent_or(&e, "starting the service"),
        },
        Command::Stop => match service::stop() {
            Ok(service::Stopped::WasRunning) => {
                println!("Service stopped.");
                ExitCode::SUCCESS
            }
            Ok(service::Stopped::AlreadyStopped) => {
                println!("Service already stopped.");
                ExitCode::SUCCESS
            }
            Err(e) => absent_or(&e, "stopping the service"),
        },
        Command::Status => match service::state() {
            Ok(state) => {
                println!("{}", readable(state));
                println!("  Journal: {}", zyr_proto::paths::service_log().display());
                ExitCode::SUCCESS
            }
            Err(e) => absent_or(&e, "service status"),
        },
    }
}

#[cfg(windows)]
fn readable(state: windows_service::service::ServiceState) -> &'static str {
    use windows_service::service::ServiceState::*;
    match state {
        Stopped => "Stopped",
        StartPending => "Starting",
        StopPending => "Stopping",
        Running => "Running",
        ContinuePending => "Resuming",
        PausePending => "Pausing",
        Paused => "Paused",
    }
}

/// Writes a line into the service's own log.
///
/// For what is done to the service from outside it, where nothing else
/// would keep a trace: an elevation started from the interface shows no
/// console, so anything printed there is read by nobody.
#[cfg(windows)]
fn noted(what: &str) {
    if let Ok(log) = Log::open(&zyr_proto::paths::service_log()) {
        log.about(crate::service::TAG)
            .write(&format!("{what}, {}", zyr_proto::version_line()));
    }
}

/// From now on, what fells this program is written in `journal`, under
/// `tag`.
///
/// Nobody reads what the service or an engine says on its console, so a
/// panic or a fault there used to leave a journal that simply stops. The
/// journal is opened here, once, and kept apart for this alone: opening
/// a file asks for memory, which a falling program may no longer have,
/// and what fells it is written without asking for any.
fn say_what_fells_it(journal: &std::path::Path, tag: &'static str) {
    let Ok(log) = Log::open(journal) else {
        return;
    };
    let log = log.about(tag);
    zyr_system::tell_what_fells_it(move |what| log.last_words(what));
}

/// Outside Windows the service has no purpose: there is no service
/// control manager to talk to, and no console session to serve.
#[cfg(not(windows))]
fn run(_command: Command) -> ExitCode {
    failure(
        "service unavailable",
        "the ZyrDesk service only exists on Windows",
    )
}

/// Reports a failure the same way everywhere, on the error stream.
fn failure(context: &str, error: impl std::fmt::Display) -> ExitCode {
    eprintln!("Failure: {context}");
    eprintln!("  {error}");
    ExitCode::FAILURE
}

/// Says a service that was never installed here, or says the failure.
///
/// Windows answers the same way whether it is asked to start, stop,
/// describe or remove a service it does not know, and its own words name
/// neither the situation nor the one thing to do about it. A machine
/// where ZyrDesk has never run meets this before anything else, and it
/// meets it once.
#[cfg(windows)]
fn absent_or(error: &windows_service::Error, context: &str) -> ExitCode {
    // Started and never came back. What Windows says about it only talks
    // of a timeout, when the question is which program it started: a
    // registration holds the path it was given, and moving the repository
    // leaves it pointing at the old path. The registered path is the one
    // thing missing to see it, and Windows never says it by itself.
    if service::never_reported(error) {
        eprintln!("The ZyrDesk service was started and never answered.");
        match service::registered_at() {
            Some(program) => {
                eprintln!("  Windows starts this one:\n    {program}");
                eprintln!(
                    "  If it is not the program you have just built, register it again,\n  in an administrator window:\n    zyrdeskd setup"
                );
            }
            None => eprintln!("  Windows did not say which program it starts."),
        }
        return ExitCode::FAILURE;
    }
    if !service::unknown(error) {
        return failure(context, with_causes(error));
    }
    eprintln!("The ZyrDesk service is not installed on this computer.");
    eprintln!("  To be installed once, in an administrator window:");
    eprintln!();
    eprintln!("      zyrdeskd setup");
    eprintln!();
    eprintln!("  ZyrDesk's window also does it by itself the first time it opens.");
    ExitCode::FAILURE
}

/// Renders an error together with what caused it.
///
/// The service library hides the system's own message behind a generic
/// wrapper: without the chain, a refused installation reads « IO error
/// in winapi call » and says nothing at all.
#[cfg(windows)]
fn with_causes(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(reason) = cause {
        text.push_str(": ");
        text.push_str(&reason.to_string());
        cause = reason.source();
    }
    text
}

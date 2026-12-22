//! Windows: the graphics card decodes and draws into the window, the
//! sound card plays.
//!
//! Every call to Windows that fails is written down with what was being
//! done and its code in hexadecimal: one line of the journal is enough
//! to know what broke on the machine it ran on.

pub mod audio;
mod device;
mod present;
mod refreshes;

pub use present::Screen;

use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::{TIMERR_NOERROR, timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW,
};
use windows::core::{Error, HRESULT, PCWSTR};
use zyr_media::trace::late_wakes;
use zyr_proto::log::Log;

/// What was being done, and how Windows refused it.
fn failure(what: &str, error: &Error) -> String {
    format!("{what}: {}", code_and_words(error.code(), &error.message()))
}

/// A code in hexadecimal, as Windows' documentation lists them, then
/// Windows' own words for it.
fn code_and_words(code: HRESULT, words: &str) -> String {
    format!("{:#010x} {}", code.0 as u32, words.trim())
}

/// The calling thread, scheduled by the multimedia class scheduler as
/// that kind of work for as long as this lives, which is on that
/// thread.
struct Multimedia(Option<HANDLE>);

impl Multimedia {
    /// Joins `task`, one of the tasks Windows lists in the registry
    /// ("Playback", "Pro Audio"...). Refused, the thread goes on at its
    /// ordinary priority, and the journal says why.
    fn join(task: PCWSTR, log: &Log) -> Self {
        let mut index = 0;
        // SAFETY: a name the macro made, a C string.
        let name = unsafe { task.to_string() }.unwrap_or_default();
        // SAFETY: a task name the macro made, and an index of ours.
        match unsafe { AvSetMmThreadCharacteristicsW(task, &mut index) } {
            Ok(handle) => {
                log.debug(&format!("this thread joined the multimedia class {name}"));
                Self(Some(handle))
            }
            Err(e) => {
                log.write(&failure(
                    &format!("AvSetMmThreadCharacteristicsW({name})"),
                    &e,
                ));
                Self(None)
            }
        }
    }
}

impl Drop for Multimedia {
    fn drop(&mut self) {
        if let Some(handle) = self.0 {
            // SAFETY: the handle joined on this same thread, left once.
            let _ = unsafe { AvRevertMmThreadCharacteristics(handle) };
        }
    }
}

/// This computer and its screen kept awake for as long as this lives,
/// which is on the thread that made it.
///
/// A film watched or a gamepad plugged in over there says nothing to this
/// Windows: with nobody touching the mouse here, it would turn the screen
/// off in the middle of the session, or go to sleep.
struct Awake(());

impl Awake {
    fn keep(log: &Log) -> Self {
        // SAFETY: plain flags for this thread, taken back on drop.
        let before = unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
        };
        if before.0 == 0 {
            log.write("keeping this screen awake was refused (SetThreadExecutionState)");
        }
        Self(())
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: as above; alone, this flag lets the screen and the
        // computer sleep again.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

/// The process's timers waking to the millisecond for as long as this
/// lives, rather than every 15.6 ms: the video thread waits 3 ms for a
/// late packet before a frame is given up and a key frame asked for.
struct FineTimers(bool);

impl FineTimers {
    const MS: u32 = 1;

    /// Refused, timers keep their pace, and the journal says so. Granted
    /// or not, it says how late a wait of a millisecond really wakes.
    fn ask(log: &Log) -> Self {
        // SAFETY: a plain value, undone once with the same value on drop.
        let granted = unsafe { timeBeginPeriod(Self::MS) } == TIMERR_NOERROR;
        if !granted {
            log.write("timers to the millisecond were refused (timeBeginPeriod)");
        }
        log.write(&format!(
            "timers: {}",
            late_wakes(Duration::from_millis(u64::from(Self::MS)))
        ));
        Self(granted)
    }
}

impl Drop for FineTimers {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: the value given to timeBeginPeriod, once.
            unsafe { timeEndPeriod(Self::MS) };
        }
    }
}

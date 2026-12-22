//! What Windows starts when the person signs in.
//!
//! Written where Windows itself looks, under the person's own account
//! and not the machine's, so it costs no administrator rights and
//! follows whoever asked for it rather than everybody on the computer.

use std::io;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegSetValueExW,
};

/// Where Windows looks for what to start with a session.
const WHERE: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Writes the command Windows runs under that name when the person signs
/// in, or with no command, takes the name away.
///
/// The name is what the person reads in the task manager's start-up tab.
pub fn start_at_sign_in(entry: &str, command: Option<&str>) -> io::Result<()> {
    let path = zyr_win32::wide(WHERE);
    let mut key: HKEY = std::ptr::null_mut();
    // Made when it is not there: an account where nothing ever started
    // with Windows does not have it yet.
    // SAFETY: a path of ours, and a key of ours to receive, closed on
    // every way out below.
    let opened = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if opened != ERROR_SUCCESS {
        return Err(io::Error::other(format!(
            "the registry refused to open ({opened})"
        )));
    }
    let done = match command {
        Some(command) => written(key, entry, command),
        None => erased(key, entry),
    };
    // SAFETY: the key opened above, closed once.
    unsafe { RegCloseKey(key) };
    done
}

/// The command Windows runs under that name when the person signs in,
/// when there is one.
pub fn started_at_sign_in(entry: &str) -> Option<String> {
    let (path, name) = (zyr_win32::wide(WHERE), zyr_win32::wide(entry));
    // As long as a path and its arguments get.
    let mut command = vec![0u16; 1024];
    let mut size = (command.len() * 2) as u32;
    // SAFETY: two texts of ours, and a block of ours whose size in bytes
    // is given; the system ends what it writes there with a zero.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            command.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (read == ERROR_SUCCESS).then(|| zyr_win32::read_wide(&command))
}

fn written(key: HKEY, entry: &str, command: &str) -> io::Result<()> {
    let name = zyr_win32::wide(entry);
    let value = zyr_win32::wide(command);
    // SAFETY: a key open for writing, and texts that outlive the call.
    let written = unsafe {
        RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast::<u8>(),
            // Bytes and not characters, the ending zero counted in.
            (value.len() * 2) as u32,
        )
    };
    if written != ERROR_SUCCESS {
        return Err(io::Error::other(format!(
            "the registry refused to write ({written})"
        )));
    }
    Ok(())
}

fn erased(key: HKEY, entry: &str) -> io::Result<()> {
    let name = zyr_win32::wide(entry);
    // SAFETY: as above.
    let erased = unsafe { RegDeleteValueW(key, name.as_ptr()) };
    // Already absent is the state that was asked for, reached.
    if erased != ERROR_SUCCESS && erased != ERROR_FILE_NOT_FOUND {
        return Err(io::Error::other(format!(
            "the registry refused to erase ({erased})"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_to_start_is_what_is_read_back_and_goes_when_taken_away() {
        let entry = format!("ZyrDesk-{}", zyr_proto::random::alphanumeric_string(8));
        assert_eq!(started_at_sign_in(&entry), None);
        let command = r#""C:\Program Files\ZyrDesk\ZyrDesk.exe""#;
        start_at_sign_in(&entry, Some(command)).unwrap();
        assert_eq!(started_at_sign_in(&entry).as_deref(), Some(command));
        start_at_sign_in(&entry, None).unwrap();
        assert_eq!(started_at_sign_in(&entry), None);
    }
}

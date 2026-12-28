//! Opens `up` in its own terminal window, so it does not need the shell that started it.

use std::{env, mem::size_of};

use anyhow::{Context, Result};
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::{
            Environment::GetCommandLineW,
            Threading::{CREATE_NEW_CONSOLE, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW},
        },
    },
    core::{HSTRING, PWSTR},
};

/// Starts this program again with the same arguments and `--in-window`.
///
/// `std::process::Command` always gives its handles to the new process. An agent that reads the
/// output of this process would then wait until the network stops.
pub fn open() -> Result<()> {
    let exe = env::current_exe()?;
    // Windows locks the current folder of a process, so do not use the folder of the caller.
    let folder = HSTRING::from(exe.parent().context("The program has no folder")?);
    let mut title: Vec<u16> = "local-wifi\0".encode_utf16().collect();
    let mut command = unsafe { GetCommandLineW().as_wide().to_vec() };
    command.extend(" --in-window\0".encode_utf16());

    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        lpTitle: PWSTR(title.as_mut_ptr()),
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            &HSTRING::from(exe.as_path()),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NEW_CONSOLE,
            None,
            &folder,
            &startup,
            &mut process,
        )
        .context("Cannot open a new window")?;
        CloseHandle(process.hThread)?;
        CloseHandle(process.hProcess)?;
    }
    Ok(())
}

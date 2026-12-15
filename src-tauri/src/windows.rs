use std::ffi::{c_void, OsString};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::{self, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows_sys::Win32::Globalization::{CompareStringOrdinal, CSTR_EQUAL};
use windows_sys::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, SW_SHOWNORMAL, WM_SETTINGCHANGE,
};

pub fn same_name(left: &str, right: &str) -> bool {
    let left: Vec<_> = left.encode_utf16().collect();
    let right: Vec<_> = right.encode_utf16().collect();
    unsafe {
        CompareStringOrdinal(
            left.as_ptr(),
            left.len() as i32,
            right.as_ptr(),
            right.len() as i32,
            1,
        ) == CSTR_EQUAL
    }
}

pub fn notify_environment_changed() {
    let environment = wide("Environment");
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            environment.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            200,
            null_mut(),
        );
    }
}

pub fn system_program(relative: &str) -> PathBuf {
    let mut buffer = [0; 260];
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len > 0 && len < buffer.len() {
        PathBuf::from(OsString::from_wide(&buffer[..len])).join(relative)
    } else {
        PathBuf::from(relative)
    }
}

pub fn user_environment() -> io::Result<Vec<(OsString, OsString)>> {
    let mut token: HANDLE = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut token) }
        == 0
    {
        return Err(io::Error::last_os_error());
    }
    let mut block: *mut c_void = null_mut();
    let created = unsafe { CreateEnvironmentBlock(&mut block, token, 0) };
    let error = io::Error::last_os_error();
    unsafe { CloseHandle(token) };
    if created == 0 {
        return Err(error);
    }

    let mut environment = Vec::new();
    // Windows returns a double-NUL-terminated block of NUL-terminated NAME=VALUE entries.
    unsafe {
        let mut entry = block.cast::<u16>();
        while *entry != 0 {
            let mut len = 0;
            while *entry.add(len) != 0 {
                len += 1;
            }
            let pair = std::slice::from_raw_parts(entry, len);
            if let Some(separator) = pair.iter().position(|&unit| unit == b'=' as u16) {
                if separator > 0 {
                    environment.push((
                        OsString::from_wide(&pair[..separator]),
                        OsString::from_wide(&pair[separator + 1..]),
                    ));
                }
            }
            entry = entry.add(len + 1);
        }
        DestroyEnvironmentBlock(block);
    }
    Ok(environment)
}

pub fn open_url(url: &str) -> bool {
    let operation = wide("open");
    let url = wide(url);
    unsafe {
        ShellExecuteW(
            null_mut(),
            operation.as_ptr(),
            url.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        ) as isize > 32
    }
}

pub fn copy_text(window: HWND, text: &str) -> Result<(), String> {
    const CF_UNICODETEXT: u32 = 13;
    let text = wide(text);
    let size = std::mem::size_of_val(text.as_slice());
    unsafe {
        if OpenClipboard(window) == 0 {
            return Err("写入剪贴板失败。".into());
        }
        let memory = GlobalAlloc(GMEM_MOVEABLE, size);
        let mut copied = false;
        if !memory.is_null() {
            let destination = GlobalLock(memory).cast::<u16>();
            if !destination.is_null() {
                ptr::copy_nonoverlapping(text.as_ptr(), destination, text.len());
                GlobalUnlock(memory);
                copied = EmptyClipboard() != 0 && !SetClipboardData(CF_UNICODETEXT, memory).is_null();
            }
            // The system owns the memory after successful SetClipboardData.
            if !copied {
                windows_sys::Win32::Foundation::GlobalFree(memory);
            }
        }
        CloseClipboard();
        if copied {
            Ok(())
        } else {
            Err("写入剪贴板失败。".into())
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

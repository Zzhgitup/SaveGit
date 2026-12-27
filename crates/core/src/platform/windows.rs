use anyhow::{Result, ensure};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    ERROR_NO_MORE_FILES, GetLastError, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

pub(crate) fn protect(bytes: &[u8], decrypt: bool) -> Result<Vec<u8>> {
    ensure!(
        !bytes.is_empty() && bytes.len() <= 64 * 1024,
        "访问令牌无效"
    );
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI reads the input only for the duration of this call and
    // allocates the output buffer with LocalAlloc. No optional entropy in v1.
    unsafe {
        let ok = if decrypt {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        ensure!(
            ok != 0 && !output.pbData.is_null(),
            "Windows 无法处理凭据，请重新输入令牌"
        );
        let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(data)
    }
}

fn image(pid: u32) -> Option<String> {
    // SAFETY: OwnedHandle closes a successful OpenProcess, and the buffer
    // capacity passed to QueryFullProcessImageNameW is measured in UTF-16 units.
    unsafe {
        let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if raw.is_null() {
            return None;
        }
        let process = OwnedHandle::from_raw_handle(raw);
        let mut buf = vec![0u16; 32768];
        let mut len = buf.len() as u32;
        if QueryFullProcessImageNameW(process.as_raw_handle(), 0, buf.as_mut_ptr(), &mut len) == 0 {
            return None;
        }
        String::from_utf16(&buf[..len as usize]).ok()
    }
}

fn key(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

pub(crate) fn running(exes: &[&str]) -> Result<Vec<String>> {
    let mut found = Vec::new();
    if exes.is_empty() {
        return Ok(found);
    }
    // SAFETY: the process snapshot handle lives through enumeration and
    // PROCESSENTRY32W is initialized with the size expected by ToolHelp.
    unsafe {
        let raw = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        ensure!(raw != INVALID_HANDLE_VALUE, "无法读取进程列表");
        let snapshot = OwnedHandle::from_raw_handle(raw);
        let mut item = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snapshot.as_raw_handle(), &mut item);
        while ok != 0 {
            let end = item
                .szExeFile
                .iter()
                .position(|&v| v == 0)
                .unwrap_or(item.szExeFile.len());
            let name = String::from_utf16_lossy(&item.szExeFile[..end]).to_lowercase();
            let matches = exes.iter().filter(|p| {
                Path::new(p)
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().to_lowercase() == name)
            });
            let mut actual = None;
            for path in matches {
                // Inaccessible same-name processes block a restore too.
                let path_on_disk =
                    actual.get_or_insert_with(|| image(item.th32ProcessID).map(|p| key(&p)));
                if path_on_disk.as_ref().is_none_or(|x| *x == key(path)) {
                    found.push((*path).to_owned());
                }
            }
            ok = Process32NextW(snapshot.as_raw_handle(), &mut item);
        }
        ensure!(
            GetLastError() == ERROR_NO_MORE_FILES,
            "进程列表读取不完整，请稍后重试"
        );
    }
    found.sort();
    found.dedup();
    Ok(found)
}

#[test]
fn detects_this_process_and_roundtrips_dpapi() -> Result<()> {
    let exe = std::env::current_exe()?.display().to_string();
    assert_eq!(running(&[&exe])?, [exe]);
    let fake = b"local test credential";
    let encrypted = protect(fake, false)?;
    assert_ne!(encrypted, fake);
    assert_eq!(protect(&encrypted, true)?, fake);
    Ok(())
}

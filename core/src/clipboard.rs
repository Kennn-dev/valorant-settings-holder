//! Copying a password: on Windows the text is marked so it stays out of
//! clipboard history (Win+V), cloud clipboard sync and clipboard monitors.

/// Puts `text` on the clipboard, kept out of history and sync. Returns
/// `Ok(false)` when this platform has no private copy (caller falls back).
#[cfg(windows)]
pub fn copy_private(text: &str) -> anyhow::Result<bool> {
    win::copy_private(text)?;
    Ok(true)
}

#[cfg(not(windows))]
pub fn copy_private(_text: &str) -> anyhow::Result<bool> {
    Ok(false)
}

#[cfg(windows)]
mod win {
    use anyhow::{anyhow, Result};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    const CF_UNICODETEXT: u32 = 13;

    /// Moveable global memory holding `bytes` (ownership passes to the clipboard).
    unsafe fn global(bytes: &[u8]) -> Result<HGLOBAL> {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))?;
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return Err(anyhow!("GlobalLock failed"));
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(h); // "error" when the lock count reaches 0 is expected
        Ok(h)
    }

    unsafe fn put(format: u32, bytes: &[u8]) -> Result<()> {
        let h = global(bytes)?;
        if let Err(e) = SetClipboardData(format, Some(HANDLE(h.0))) {
            // Not taken by the clipboard: still ours to free.
            let _ = GlobalFree(Some(h));
            return Err(e.into());
        }
        Ok(())
    }

    unsafe fn marker(name: PCWSTR) -> u32 {
        RegisterClipboardFormatW(name)
    }

    pub fn copy_private(text: &str) -> Result<()> {
        let mut utf16: Vec<u8> = text.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect();
        let zero = 0u32.to_le_bytes();
        unsafe {
            // Another app (clipboard manager, RDP) may hold it for a moment.
            let mut opened = OpenClipboard(None);
            for _ in 0..5 {
                if opened.is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
                opened = OpenClipboard(None);
            }
            opened?;
            let res = (|| -> Result<()> {
                EmptyClipboard()?;
                put(CF_UNICODETEXT, &utf16)?;
                put(marker(w!("ExcludeClipboardContentFromMonitorProcessing")), &zero)?;
                put(marker(w!("CanIncludeInClipboardHistory")), &zero)?;
                put(marker(w!("CanUploadToCloudClipboard")), &zero)?;
                Ok(())
            })();
            if res.is_err() {
                // Never leave the password behind without its privacy marks.
                let _ = EmptyClipboard();
            }
            let _ = CloseClipboard();
            utf16.fill(0);
            res
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(windows))]
    #[test]
    fn non_windows_reports_no_private_copy() {
        assert!(!super::copy_private("x").unwrap());
    }
}

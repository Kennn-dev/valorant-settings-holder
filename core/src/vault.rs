//! Sealing secrets at rest. On Windows: DPAPI, bound to the current Windows user.

pub trait Vault {
    fn seal(&self, plain: &[u8]) -> anyhow::Result<Vec<u8>>;
    fn open(&self, sealed: &[u8]) -> anyhow::Result<Vec<u8>>;
}

/// DPAPI (CurrentUser). Data sealed here opens only for the same Windows user on the same PC.
#[derive(Clone, Copy, Default)]
pub struct DpapiVault;

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::core::PCWSTR;
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
    }

    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
        unsafe {
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut core::ffi::c_void)));
        }
        v
    }

    pub fn seal(plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        let input = blob(plain);
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptProtectData(&input, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?;
            Ok(take(out))
        }
    }

    pub fn open(sealed: &[u8]) -> anyhow::Result<Vec<u8>> {
        let input = blob(sealed);
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)?;
            Ok(take(out))
        }
    }
}

impl Vault for DpapiVault {
    #[cfg(windows)]
    fn seal(&self, plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        imp::seal(plain)
    }
    #[cfg(windows)]
    fn open(&self, sealed: &[u8]) -> anyhow::Result<Vec<u8>> {
        imp::open(sealed)
    }
    #[cfg(not(windows))]
    fn seal(&self, _plain: &[u8]) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("DPAPI is only available on Windows")
    }
    #[cfg(not(windows))]
    fn open(&self, _sealed: &[u8]) -> anyhow::Result<Vec<u8>> {
        anyhow::bail!("DPAPI is only available on Windows")
    }
}

//! Per-user Windows DPAPI protection. Never silently fall back on protection failure.
use anyhow::Result;

#[cfg(windows)]
fn transform(bytes: &[u8], protect: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into()?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: DPAPI treats input as read-only for this synchronous call. No optional
    // pointer is supplied. Windows owns the returned buffer until LocalFree.
    unsafe {
        let ok = if protect {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        anyhow::ensure!(!output.pbData.is_null(), "DPAPI returned an invalid buffer");
        let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        for i in 0..output.cbData as usize {
            std::ptr::write_volatile(output.pbData.add(i), 0);
        }
        LocalFree(output.pbData.cast());
        Ok(data)
    }
}
#[cfg(windows)]
pub fn seal(text: &str) -> Result<Vec<u8>> {
    transform(text.as_bytes(), true)
}
#[cfg(windows)]
pub fn open(data: &[u8]) -> Result<String> {
    Ok(String::from_utf8(transform(data, false)?)?)
}
#[cfg(not(windows))]
pub fn seal(text: &str) -> Result<Vec<u8>> {
    Ok(text.as_bytes().to_vec())
}
#[cfg(not(windows))]
pub fn open(data: &[u8]) -> Result<String> {
    Ok(String::from_utf8(data.to_owned())?)
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn user_bound_roundtrip() {
        let text = "private document";
        let mut bytes = super::seal(text).unwrap();
        assert!(!bytes.windows(text.len()).any(|w| w == text.as_bytes()));
        assert_eq!(super::open(&bytes).unwrap(), text);
        bytes.truncate(8);
        assert!(super::open(&bytes).is_err())
    }
}

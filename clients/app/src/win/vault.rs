//! API keys in Windows Credential Manager, encrypted by Windows for this
//! user. Never in a file, never in a log.

use std::collections::HashMap;
use std::sync::Mutex;

use windows::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME};
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{PCWSTR, PWSTR};

use super::wide;

/// What was read, so a snapshot of the app asks Windows only once.
#[derive(Default)]
pub struct Vault(Mutex<HashMap<String, Option<String>>>);

fn target(name: &str) -> Vec<u16> {
    wide(&format!("DriVon/{name}"))
}

impl Vault {
    pub fn get(&self, name: &str) -> Option<String> {
        let mut seen = self.0.lock().unwrap_or_else(|e| e.into_inner());
        seen.entry(name.into()).or_insert_with(|| read(name)).clone()
    }

    pub fn set(&self, name: &str, value: Option<&str>) -> Result<(), String> {
        let t = target(name);
        // SAFETY: every pointer in the credential outlives the call.
        unsafe {
            match value {
                Some(v) => {
                    let (mut t, mut user, mut blob) = (t, wide("DriVon"), v.as_bytes().to_vec());
                    let c = CREDENTIALW {
                        Type: CRED_TYPE_GENERIC,
                        TargetName: PWSTR(t.as_mut_ptr()),
                        UserName: PWSTR(user.as_mut_ptr()),
                        CredentialBlob: blob.as_mut_ptr(),
                        CredentialBlobSize: blob.len() as u32,
                        Persist: CRED_PERSIST_LOCAL_MACHINE,
                        LastWritten: FILETIME::default(),
                        ..Default::default()
                    };
                    CredWriteW(&c, 0).map_err(|e| format!("Windows Credential Manager did not save the key: {e}"))?;
                }
                None => match CredDeleteW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None) {
                    Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => {
                        return Err(format!("Windows Credential Manager did not delete the key: {e}"));
                    }
                    _ => {}
                },
            }
        }
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(name.into(), value.map(String::from));
        Ok(())
    }
}

fn read(name: &str) -> Option<String> {
    let t = target(name);
    let mut c: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: the credential is copied, then freed with CredFree.
    unsafe {
        CredReadW(PCWSTR(t.as_ptr()), CRED_TYPE_GENERIC, None, &mut c).ok()?;
        let blob = std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize);
        let key = String::from_utf8(blob.to_vec()).ok();
        CredFree(c.cast());
        key.filter(|k| !k.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_can_be_saved_read_and_deleted() {
        let v = Vault::default();
        v.set("DRIVON_TEST_KEY", Some("abc-123")).unwrap();
        assert_eq!(Vault::default().get("DRIVON_TEST_KEY").as_deref(), Some("abc-123"));
        v.set("DRIVON_TEST_KEY", None).unwrap();
        v.set("DRIVON_TEST_KEY", None).unwrap();
        assert_eq!(Vault::default().get("DRIVON_TEST_KEY"), None);
    }
}

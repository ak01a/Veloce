//! Windows-only, explicit opt-in. DPAPI protects the entire record for this user.
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

type Result<T> = std::result::Result<T, &'static str>;
const SAVE: &str = "Could not save setup securely. Try again without remembering it.";
const READ: &str = "Cannot unlock saved setup. Forget it and enter your key again.";
const CHANGED: &str =
    "Soloist moved or changed. Choose the official player again and re-enter your key.";

pub fn file() -> PathBuf {
    crate::home().join("setup.dpapi")
}

fn crypt(bytes: &mut [u8], protect: bool) -> Result<Vec<u8>> {
    let error = if protect { SAVE } else { READ };
    if bytes.is_empty() || bytes.len() > 65536 {
        return Err(error);
    }
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // DPAPI allocates output. Copy it before freeing, and wipe plaintext.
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
        if ok == 0 || output.pbData.is_null() {
            return Err(error);
        }
        let buf = std::slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let copy = buf.to_vec();
        if !protect {
            wipe(buf);
        }
        LocalFree(output.pbData.cast());
        Ok(copy)
    }
}
fn wipe(data: &mut [u8]) {
    for b in data {
        unsafe {
            std::ptr::write_volatile(b, 0);
        }
    }
}
fn fingerprint(path: &Path) -> Result<String> {
    let mut exe = fs::File::open(path).map_err(|_| CHANGED)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut exe, &mut hash).map_err(|_| CHANGED)?;
    Ok(format!("{:x}", hash.finalize()))
}
pub struct Pending(Vec<u8>);
impl Pending {
    pub fn prepare(exe: &Path, key: &str, tray: bool) -> Result<Self> {
        let path = exe.canonicalize().map_err(|_| CHANGED)?;
        let mut data =
            serde_json::to_vec(&(1u8, &path, key, tray, fingerprint(&path)?)).map_err(|_| SAVE)?;
        let encrypted = crypt(&mut data, true);
        wipe(&mut data);
        encrypted.map(Self)
    }
    pub fn save(self) -> Result<()> {
        fs::create_dir_all(crate::home()).map_err(|_| SAVE)?;
        fs::write(file(), self.0).map_err(|_| SAVE)
    }
}
fn decode(mut bytes: Vec<u8>) -> Result<(PathBuf, String, bool)> {
    let mut data = crypt(&mut bytes, false)?;
    let decoded = serde_json::from_slice::<(u8, PathBuf, String, bool, String)>(&data);
    wipe(&mut data);
    let (version, exe, key, tray, digest) = decoded.map_err(|_| READ)?;
    if version != 1 || key.is_empty() || !exe.is_absolute() {
        return Err(READ);
    }
    if fingerprint(&exe)? != digest {
        return Err(CHANGED);
    }
    Ok((exe, key, tray))
}
pub fn load() -> Result<(PathBuf, String, bool)> {
    let path = file();
    if fs::metadata(&path).map_err(|_| READ)?.len() > 65536 {
        return Err(READ);
    }
    decode(fs::read(path).map_err(|_| READ)?)
}
pub fn forget() -> Result<()> {
    match fs::remove_file(file()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Could not remove saved setup. Check your profile permissions."),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encrypted_setup_round_trip_and_replacement_guard() {
        let path = std::env::temp_dir().join(format!(
            "veloce-check-{}-{}.tmp",
            std::process::id(),
            getrandom::u64().unwrap()
        ));
        fs::write(&path, b"original").unwrap();
        let data = Pending::prepare(&path, "test-only-key", true).unwrap().0;
        assert!(!data.windows(13).any(|p| p == b"test-only-key"));
        let (exe, key, tray) = decode(data.clone()).unwrap();
        assert_eq!(exe, path.canonicalize().unwrap());
        assert!(tray && key == "test-only-key");
        let mut damaged = data.clone();
        let last = damaged.len() - 1;
        damaged[last] ^= 1;
        assert!(decode(damaged).is_err());
        fs::write(&path, b"replacement").unwrap();
        assert_eq!(decode(data).err(), Some(CHANGED));
        fs::remove_file(path).unwrap();
    }
}

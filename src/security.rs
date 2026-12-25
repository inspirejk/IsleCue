// File integrity checks for the bundled Windows binaries.
// This is not a substitute for publisher signatures or a protected install directory.
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub const PRESENTMON_SHA256: &str =
    "809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a";
pub const ONNX_SHA256: &str = "579b636403983254346a5c1d80bd28f1519cd1e284cd204f8d4ff41f8d711559";
pub const ONNX_SHARED_SHA256: &str =
    "ba00ea1ef846c9b909c7854bc56c51051a20f9773b3e1153dda118d4b85d0b93";

pub fn verify_file(path: &Path, bytes: u64, expected: &str) -> io::Result<bool> {
    let mut file = File::open(path)?;
    if !file.metadata()?.is_file() || file.metadata()?.len() != bytes {
        return Ok(false);
    }
    let mut hash = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > bytes {
            return Ok(false);
        }
        hash.update(&buf[..n]);
    }
    Ok(total == bytes && format!("{:x}", hash.finalize()) == expected)
}

#[cfg(windows)]
pub fn system_dir() -> Option<std::path::PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(buf: *mut u16, size: u32) -> u32;
    }
    let mut buf = [0u16; 32768];
    let count = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if count == 0 || count >= buf.len() {
        return None;
    }
    let path = std::path::PathBuf::from(OsString::from_wide(&buf[..count]));
    path.is_absolute().then_some(path)
}

#[cfg(windows)]
pub fn restrict_dll_search() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetDefaultDllDirectories(flags: u32) -> i32;
    }
    // Application directory and trusted system directories; exclude CWD and PATH.
    unsafe { SetDefaultDllDirectories(0x1000) != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integrity_rejects_changed_content_and_size() {
        let path = std::env::temp_dir().join(format!("islecue-integrity-{}", std::process::id()));
        let data = b"abc";
        let digest = format!("{:x}", Sha256::digest(data));
        std::fs::write(&path, data).unwrap();
        assert!(verify_file(&path, 3, &digest).unwrap());
        assert!(!verify_file(&path, 4, &digest).unwrap());
        std::fs::write(&path, b"abd").unwrap();
        assert!(!verify_file(&path, 3, &digest).unwrap());
        std::fs::remove_file(&path).unwrap();
    }
}

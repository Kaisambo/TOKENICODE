use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

// Deliberately no Debug: these fields must not appear in diagnostics.
#[derive(Deserialize, Serialize)]
pub struct Tokens {
    access_token: String,
    refresh_token: String,
}
impl Tokens {
    pub fn new(access_token: String, refresh_token: String) -> io::Result<Self> {
        if access_token.is_empty() || refresh_token.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid_tokens"));
        }
        Ok(Self { access_token, refresh_token })
    }
    pub fn access_token(&self) -> &str { &self.access_token }
    pub fn refresh_token(&self) -> &str { &self.refresh_token }
    pub fn refreshed(&self, access: String, refresh: Option<String>) -> io::Result<Self> {
        Self::new(access, refresh.unwrap_or_else(|| self.refresh_token.clone()))
    }
}

pub struct TokenStore { path: PathBuf }
impl TokenStore {
    pub fn new(path: PathBuf) -> Self { Self { path } }
    pub fn load(&self) -> io::Result<Option<Tokens>> {
        let file = match fs::File::open(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        let t: Tokens = serde_json::from_reader(file).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid_token_file"))?;
        Tokens::new(t.access_token, t.refresh_token).map(Some)
    }
    pub fn save(&self, tokens: &Tokens) -> io::Result<()> {
        let dir = self.path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(dir)?;
        #[cfg(not(windows))]
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        #[cfg(windows)]
        let mut tmp = tempfile::Builder::new().make_in(dir, private_file)?;
        serde_json::to_writer(tmp.as_file_mut(), tokens)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path).map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(windows)]
fn private_file(path: &std::path::Path) -> io::Result<fs::File> {
    use std::{os::windows::{ffi::OsStrExt, io::FromRawHandle}, ptr};
    use windows_sys::Win32::{
        Foundation::{LocalFree, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE},
        Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SECURITY_ATTRIBUTES},
        Storage::FileSystem::{CreateFileW, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ},
    };
    let name: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // Protected DACL: owner rights only, no inherited ACEs from the parent.
    let acl: Vec<_> = "D:P(A;;FA;;;OW)\0".encode_utf16().collect();
    let mut sd = ptr::null_mut();
    // SAFETY: strings are NUL-terminated; sd lives until CreateFileW returns.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(acl.as_ptr(), 1, &mut sd, ptr::null_mut()) == 0 {
            return Err(io::Error::last_os_error());
        }
        let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
        let h = CreateFileW(name.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_DELETE, &sa, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, ptr::null_mut());
        let result = if h == INVALID_HANDLE_VALUE { Err(io::Error::last_os_error()) } else { Ok(fs::File::from_raw_handle(h)) };
        LocalFree(sd);
        result
    }
}

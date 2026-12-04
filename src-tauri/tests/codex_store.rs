use tokenicode_lib::codex::token_store::{TokenStore, Tokens};

#[test]
fn replaces_and_reopens_without_losing_refresh_token() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("codex-auth.json");
    let store = TokenStore::new(path.clone());
    assert!(store.load().unwrap().is_none());
    let first = Tokens::new("test-first".into(), "test-refresh".into()).unwrap();
    store.save(&first).unwrap();
    let next = first.refreshed("test-second".into(), None).unwrap();
    store.save(&next).unwrap();
    let read = TokenStore::new(path.clone()).load().unwrap().unwrap();
    assert_eq!(read.access_token(), "test-second");
    assert_eq!(read.refresh_token(), "test-refresh");
    assert!(first.refreshed(String::new(), None).is_err());
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
    #[cfg(windows)] {
        // Inspect only the descriptor; the child process never reads the token file.
        let check = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", "$ErrorActionPreference='Stop'; $acl=Get-Acl -LiteralPath $env:CODEX_TEST_ACL_PATH; $rules=$acl.GetAccessRules($true,$true,[System.Security.Principal.SecurityIdentifier]); if (!$acl.AreAccessRulesProtected -or $rules.Count -ne 1 -or $rules[0].IdentityReference.Value -ne 'S-1-3-4' -or $rules[0].AccessControlType -ne 'Allow') { exit 1 }"])
            .env("CODEX_TEST_ACL_PATH", &path).status().unwrap();
        assert!(check.success(), "expected protected owner-only DACL after replacement");
    }
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

#[cfg(windows)]
#[test]
fn locked_destination_preserves_old_file() {
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("codex-auth.json");
    let store = TokenStore::new(path.clone());
    let first = Tokens::new("test-old".into(), "test-r".into()).unwrap();
    store.save(&first).unwrap();
    let locked = OpenOptions::new().read(true).share_mode(1).open(path).unwrap();
    assert!(store.save(&first.refreshed("test-new".into(), None).unwrap()).is_err());
    drop(locked);
    assert_eq!(store.load().unwrap().unwrap().access_token(), "test-old");
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
}

use log::info;
use tauri::Manager;

/// SHA-1 thumbprint (upper-case hex) of the first certificate in a PEM text.
///
/// The trust store may still hold an older "KanColle Browser CA" whose key was
/// lost when the data directory was recreated, so the store is searched for
/// this exact certificate and never for the shared subject name.
fn certificate_thumbprint(pem: &str) -> Option<String> {
    use base64::Engine;
    use sha1::{Digest, Sha1};

    const BEGIN: &str = "-----BEGIN CERTIFICATE-----";
    const END: &str = "-----END CERTIFICATE-----";
    let body_start = pem.find(BEGIN)? + BEGIN.len();
    let body_len = pem[body_start..].find(END)?;
    let encoded: String = pem[body_start..body_start + body_len]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let der = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    if der.is_empty() {
        return None;
    }
    Some(
        Sha1::digest(&der)
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect(),
    )
}

/// Whether `security find-certificate -a -Z` output lists the thumbprint.
#[cfg(any(target_os = "macos", test))]
fn keychain_lists_thumbprint(output: &str, thumbprint: &str) -> bool {
    output
        .lines()
        .filter_map(|line| line.trim().strip_prefix("SHA-1 hash:"))
        .any(|hash| hash.trim().eq_ignore_ascii_case(thumbprint))
}

/// Check if the CA certificate the proxy signs with is installed in the
/// system trust store.
#[tauri::command]
pub(crate) fn is_ca_installed(app: tauri::AppHandle) -> bool {
    let Ok(data_dir) = app.path().app_local_data_dir() else {
        return false;
    };
    let pem_path = crate::proxy::ca_pem_path(&data_dir);
    let Some(thumbprint) = std::fs::read_to_string(&pem_path)
        .ok()
        .as_deref()
        .and_then(certificate_thumbprint)
    else {
        info!("CA certificate at {} is not readable", pem_path.display());
        return false;
    };
    let installed = is_thumbprint_trusted(&thumbprint);
    if !installed {
        info!("CA certificate {thumbprint} is not in the trust store");
    }
    installed
}

fn is_thumbprint_trusted(thumbprint: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        let output = std::process::Command::new("security")
            .args(["find-certificate", "-a", "-Z", "-c", "KanColle Browser CA"])
            .output();
        match output {
            Ok(o) if o.status.success() => {
                keychain_lists_thumbprint(&String::from_utf8_lossy(&o.stdout), thumbprint)
            }
            _ => false,
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        // A certificate ID that is a SHA-1 hash matches that certificate only.
        // (certutil reads an all-decimal ID as a store index; a real SHA-1
        // thumbprint made only of digits 0-9 is not a practical case.)
        let output = std::process::Command::new("certutil")
            .args(["-verifystore", "Root", thumbprint])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match output {
            Ok(o) => o.status.success(),
            Err(_) => false,
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = thumbprint;
        false
    }
}

/// Install the CA certificate into the system trust store.
#[tauri::command]
pub(crate) fn install_ca_cert(app: tauri::AppHandle) -> Result<(), String> {
    let data_dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let pem_path = crate::proxy::ca_pem_path(&data_dir);

    if !pem_path.exists() {
        return Err("CA certificate file not found. Proxy may not have started yet.".to_string());
    }

    let pem_str = pem_path.to_str().unwrap();
    info!("Installing CA certificate from: {}", pem_path.display());

    #[cfg(target_os = "macos")]
    {
        let keychain = format!(
            "{}/Library/Keychains/login.keychain-db",
            std::env::var("HOME").unwrap_or_default()
        );

        // Step 1: Import certificate to login keychain
        let import_output = std::process::Command::new("security")
            .args(["import", pem_str, "-k", &keychain, "-t", "cert"])
            .output()
            .map_err(|e| format!("Failed to run security import: {}", e))?;

        if !import_output.status.success() {
            let stderr = String::from_utf8_lossy(&import_output.stderr);
            if !stderr.contains("already exists") {
                return Err(format!("Failed to import certificate: {}", stderr));
            }
            info!("CA certificate already in keychain, updating trust...");
        } else {
            info!("CA certificate imported to keychain");
        }

        // Step 2: Set trust as root CA (triggers macOS password dialog)
        let trust_output = std::process::Command::new("security")
            .args([
                "add-trusted-cert",
                "-d",
                "-r",
                "trustRoot",
                "-k",
                &keychain,
                pem_str,
            ])
            .output()
            .map_err(|e| format!("Failed to run security add-trusted-cert: {}", e))?;

        if trust_output.status.success() {
            info!("CA certificate trusted for SSL successfully");
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&trust_output.stderr);
            Err(format!("Failed to set certificate trust: {}", stderr))
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        // Use PowerShell Start-Process -Verb RunAs to trigger UAC elevation dialog
        // This allows certificate installation without running the app as administrator
        let escaped_path = pem_str.replace('\'', "''");
        let script = format!(
            "try {{ $p = Start-Process -FilePath 'certutil.exe' -ArgumentList '-addstore','Root','\"{}\"' -Verb RunAs -Wait -PassThru; exit $p.ExitCode }} catch {{ Write-Error $_.Exception.Message; exit 1 }}",
            escaped_path
        );

        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to run certutil: {}", e))?;

        if output.status.success() {
            info!("CA certificate installed to Windows trust store");
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("canceled") || stderr.contains("cancelled") {
                Err("Certificate installation was cancelled by user.".to_string())
            } else {
                Err(format!("Failed to install certificate: {}", stderr))
            }
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Err("Certificate installation not supported on this platform".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // DER bytes "abc": SHA-1 is the FIPS 180 example digest.
    const ABC_SHA1: &str = "A9993E364706816ABA3E25717850C26C9CD0D89D";

    #[test]
    fn thumbprint_is_sha1_of_the_decoded_certificate() {
        let pem = "-----BEGIN CERTIFICATE-----\nYWJj\n-----END CERTIFICATE-----\n";
        assert_eq!(certificate_thumbprint(pem).as_deref(), Some(ABC_SHA1));
    }

    #[test]
    fn thumbprint_ignores_line_wrapping_and_surrounding_text() {
        let pem = concat!(
            "note\r\n-----BEGIN CERTIFICATE-----\r\nYW\r\nJj\r\n-----END CERTIFICATE-----\r\n",
            "-----BEGIN CERTIFICATE-----\nZGVm\n-----END CERTIFICATE-----\n",
        );
        assert_eq!(certificate_thumbprint(pem).as_deref(), Some(ABC_SHA1));
    }

    #[test]
    fn different_certificates_have_different_thumbprints() {
        let other = "-----BEGIN CERTIFICATE-----\nZGVm\n-----END CERTIFICATE-----\n";
        assert_ne!(certificate_thumbprint(other).as_deref(), Some(ABC_SHA1));
    }

    #[test]
    fn unreadable_certificates_have_no_thumbprint() {
        assert_eq!(certificate_thumbprint(""), None);
        assert_eq!(
            certificate_thumbprint("-----BEGIN CERTIFICATE-----\nYWJj\n"),
            None
        );
        assert_eq!(
            certificate_thumbprint("-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----"),
            None
        );
        assert_eq!(
            certificate_thumbprint("-----BEGIN CERTIFICATE-----\n-----END CERTIFICATE-----"),
            None
        );
    }

    #[test]
    fn keychain_match_requires_the_same_thumbprint() {
        let output =
            "SHA-256 hash: 00\nSHA-1 hash: a9993e364706816aba3e25717850c26c9cd0d89d\nkeychain: x\n";
        assert!(keychain_lists_thumbprint(output, ABC_SHA1));
        // Same subject name, different certificate.
        let stale = "SHA-1 hash: 43E6D5E88C8DC6DA5682CAE182453F8FEE032CC1\n    \"labl\"<blob>=\"KanColle Browser CA\"\n";
        assert!(!keychain_lists_thumbprint(stale, ABC_SHA1));
        assert!(!keychain_lists_thumbprint("", ABC_SHA1));
    }
}

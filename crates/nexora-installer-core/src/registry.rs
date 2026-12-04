//! Trait-abstracted Windows HKCU Registry management (Uninstall, Autostart, File Associations).

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallEntry {
    pub key_name: String,
    pub display_name: String,
    pub display_version: String,
    pub publisher: String,
    pub install_location: String,
    pub display_icon: String,
    pub estimated_size_kb: u32,
    pub uninstall_string: String,
    pub quiet_uninstall_string: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileAssocConfig {
    pub extension: String, // e.g. ".nexora"
    pub prog_id: String,   // e.g. "Nexora.Diagram"
    pub friendly_name: String,
    pub mime_type: String,
    pub exe_path: String,
    pub icon_path: String,
}

pub trait RegistryStore {
    fn set_string(&mut self, subkey: &str, name: &str, value: &str) -> Result<(), String>;
    fn set_u32(&mut self, subkey: &str, name: &str, value: u32) -> Result<(), String>;
    fn get_string(&self, subkey: &str, name: &str) -> Option<String>;
    fn delete_value(&mut self, subkey: &str, name: &str) -> Result<(), String>;
    fn delete_tree(&mut self, subkey: &str) -> Result<(), String>;
}

pub fn uninstall_subkey(key_name: &str) -> String {
    format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{key_name}")
}

pub const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn register_uninstall<R: RegistryStore>(
    store: &mut R,
    entry: &UninstallEntry,
) -> Result<(), String> {
    let key = uninstall_subkey(&entry.key_name);
    store.set_string(&key, "DisplayName", &entry.display_name)?;
    store.set_string(&key, "DisplayVersion", &entry.display_version)?;
    store.set_string(&key, "Publisher", &entry.publisher)?;
    store.set_string(&key, "InstallLocation", &entry.install_location)?;
    store.set_string(&key, "DisplayIcon", &entry.display_icon)?;
    store.set_u32(&key, "EstimatedSize", entry.estimated_size_kb)?;
    store.set_string(&key, "UninstallString", &entry.uninstall_string)?;
    store.set_string(&key, "QuietUninstallString", &entry.quiet_uninstall_string)?;
    store.set_u32(&key, "NoModify", 1)?;
    store.set_u32(&key, "NoRepair", 0)?;
    Ok(())
}

pub fn unregister_uninstall<R: RegistryStore>(store: &mut R, key_name: &str) -> Result<(), String> {
    store.delete_tree(&uninstall_subkey(key_name))
}

pub fn read_installed_version<R: RegistryStore>(
    store: &R,
    key_name: &str,
) -> Option<(String, String)> {
    let key = uninstall_subkey(key_name);
    let ver = store.get_string(&key, "DisplayVersion")?;
    let loc = store
        .get_string(&key, "InstallLocation")
        .unwrap_or_default();
    Some((ver, loc))
}

pub fn detect_legacy_nsis_uninstaller<R: RegistryStore>(
    store: &R,
    key_name: &str,
) -> Option<String> {
    let key = uninstall_subkey(key_name);
    let uninst = store.get_string(&key, "UninstallString")?;
    let lower = uninst.to_ascii_lowercase();
    if lower.contains("uninstall.exe") && !lower.contains("--uninstall") {
        let cleaned = uninst.trim().trim_matches('"').to_string();
        if Path::new(&cleaned).exists() {
            return Some(cleaned);
        }
    }
    None
}

pub fn set_autostart<R: RegistryStore>(
    store: &mut R,
    app_name: &str,
    exe_path: Option<&str>,
) -> Result<(), String> {
    match exe_path {
        Some(exe) => store.set_string(RUN_SUBKEY, app_name, &format!("\"{exe}\"")),
        None => {
            let _ = store.delete_value(RUN_SUBKEY, app_name);
            Ok(())
        }
    }
}

pub fn register_file_association<R: RegistryStore>(
    store: &mut R,
    cfg: &FileAssocConfig,
) -> Result<(), String> {
    let ext_key = format!(r"Software\Classes\{}", cfg.extension);
    store.set_string(&ext_key, "", &cfg.prog_id)?;
    store.set_string(&ext_key, "Content Type", &cfg.mime_type)?;

    let prog_key = format!(r"Software\Classes\{}", cfg.prog_id);
    store.set_string(&prog_key, "", &cfg.friendly_name)?;
    store.set_string(
        &format!(r"{prog_key}\DefaultIcon"),
        "",
        &format!("\"{}\",0", cfg.icon_path),
    )?;
    store.set_string(
        &format!(r"{prog_key}\shell\open\command"),
        "",
        &format!("\"{}\" \"%1\"", cfg.exe_path),
    )?;
    Ok(())
}

pub fn unregister_file_association<R: RegistryStore>(
    store: &mut R,
    extension: &str,
    prog_id: &str,
) -> Result<(), String> {
    let _ = store.delete_tree(&format!(r"Software\Classes\{extension}"));
    let _ = store.delete_tree(&format!(r"Software\Classes\{prog_id}"));
    Ok(())
}

/// Real Windows HKCU registry store.
#[cfg(windows)]
pub struct WindowsHkcuRegistry;

#[cfg(windows)]
impl RegistryStore for WindowsHkcuRegistry {
    fn set_string(&mut self, subkey: &str, name: &str, value: &str) -> Result<(), String> {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(subkey)
            .map_err(|e| format!("create_subkey {subkey} failed: {e}"))?;
        key.set_value(name, &value)
            .map_err(|e| format!("set_value {name} failed: {e}"))
    }

    fn set_u32(&mut self, subkey: &str, name: &str, value: u32) -> Result<(), String> {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(subkey)
            .map_err(|e| format!("create_subkey {subkey} failed: {e}"))?;
        key.set_value(name, &value)
            .map_err(|e| format!("set_value {name} failed: {e}"))
    }

    fn get_string(&self, subkey: &str, name: &str) -> Option<String> {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let key = hkcu.open_subkey(subkey).ok()?;
        key.get_value(name).ok()
    }

    fn delete_value(&mut self, subkey: &str, name: &str) -> Result<(), String> {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey_with_flags(subkey, winreg::enums::KEY_SET_VALUE) {
            let _ = key.delete_value(name);
        }
        Ok(())
    }

    fn delete_tree(&mut self, subkey: &str) -> Result<(), String> {
        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(subkey);
        Ok(())
    }
}

/// In-memory mock registry for deterministic cross-platform unit tests.
#[derive(Default)]
pub struct MockRegistry {
    pub strings: HashMap<(String, String), String>,
    pub dwords: HashMap<(String, String), u32>,
}

impl RegistryStore for MockRegistry {
    fn set_string(&mut self, subkey: &str, name: &str, value: &str) -> Result<(), String> {
        self.strings
            .insert((subkey.to_string(), name.to_string()), value.to_string());
        Ok(())
    }
    fn set_u32(&mut self, subkey: &str, name: &str, value: u32) -> Result<(), String> {
        self.dwords
            .insert((subkey.to_string(), name.to_string()), value);
        Ok(())
    }
    fn get_string(&self, subkey: &str, name: &str) -> Option<String> {
        self.strings
            .get(&(subkey.to_string(), name.to_string()))
            .cloned()
    }
    fn delete_value(&mut self, subkey: &str, name: &str) -> Result<(), String> {
        self.strings.remove(&(subkey.to_string(), name.to_string()));
        self.dwords.remove(&(subkey.to_string(), name.to_string()));
        Ok(())
    }
    fn delete_tree(&mut self, subkey: &str) -> Result<(), String> {
        let prefix = format!(r"{subkey}\");
        self.strings
            .retain(|(k, _), _| k != subkey && !k.starts_with(&prefix));
        self.dwords
            .retain(|(k, _), _| k != subkey && !k.starts_with(&prefix));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_and_cleans_uninstall_autostart_and_file_assoc() {
        let mut reg = MockRegistry::default();
        let entry = UninstallEntry {
            key_name: "Nexora".into(),
            display_name: "Nexora".into(),
            display_version: "1.6.0".into(),
            publisher: "Taha Arefi".into(),
            install_location: r"C:\Users\Test\AppData\Local\Programs\Nexora".into(),
            display_icon: r"C:\Users\Test\AppData\Local\Programs\Nexora\nexora.exe".into(),
            estimated_size_kb: 4200,
            uninstall_string: r#""C:\Users\Test\AppData\Local\Programs\Nexora\Nexora-Setup.exe" --uninstall"#.into(),
            quiet_uninstall_string: r#""C:\Users\Test\AppData\Local\Programs\Nexora\Nexora-Setup.exe" --uninstall --silent"#.into(),
        };
        register_uninstall(&mut reg, &entry).unwrap();
        assert_eq!(
            read_installed_version(&reg, "Nexora"),
            Some((
                "1.6.0".into(),
                r"C:\Users\Test\AppData\Local\Programs\Nexora".into()
            ))
        );

        set_autostart(&mut reg, "Nexora", Some(r"C:\Programs\Nexora\nexora.exe")).unwrap();
        assert!(reg.get_string(RUN_SUBKEY, "Nexora").is_some());

        register_file_association(
            &mut reg,
            &FileAssocConfig {
                extension: ".nexora".into(),
                prog_id: "Nexora.Diagram".into(),
                friendly_name: "Nexora Diagram".into(),
                mime_type: "application/vnd.nexora.diagram".into(),
                exe_path: r"C:\Programs\Nexora\nexora.exe".into(),
                icon_path: r"C:\Programs\Nexora\nexora.exe".into(),
            },
        )
        .unwrap();
        assert_eq!(
            reg.get_string(r"Software\Classes\.nexora", ""),
            Some("Nexora.Diagram".into())
        );

        unregister_file_association(&mut reg, ".nexora", "Nexora.Diagram").unwrap();
        unregister_uninstall(&mut reg, "Nexora").unwrap();
        set_autostart(&mut reg, "Nexora", None).unwrap();
        assert!(read_installed_version(&reg, "Nexora").is_none());
        assert!(reg.get_string(RUN_SUBKEY, "Nexora").is_none());
    }
}

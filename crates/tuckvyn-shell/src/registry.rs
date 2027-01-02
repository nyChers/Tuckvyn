//! Registry abstraction: a small trait so the Windows plan can be unit-tested
//! against an in-memory registry on any host, with a real `HKCU`-only backend
//! on Windows.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::ShellError;

/// Registry value type as far as shell integration is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RegKind {
    /// `REG_SZ`
    Sz,
    /// `REG_NONE` (used for marker values such as `OpenWithProgids` entries)
    None,
    /// Any other type; read as "present but not ours".
    Other,
}

/// A registry value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegValue {
    pub kind: RegKind,
    pub text: Option<String>,
}

impl RegValue {
    /// A `REG_SZ` value.
    pub fn sz(text: impl Into<String>) -> Self {
        Self {
            kind: RegKind::Sz,
            text: Some(text.into()),
        }
    }

    /// An empty `REG_NONE` marker value.
    pub fn empty() -> Self {
        Self {
            kind: RegKind::None,
            text: None,
        }
    }

    /// Human-readable representation for status reports.
    pub fn display(&self) -> String {
        match (&self.kind, &self.text) {
            (RegKind::Sz, Some(text)) => format!("REG_SZ {text:?}"),
            (RegKind::None, _) => "REG_NONE".to_string(),
            (RegKind::Other, _) => "REG_OTHER".to_string(),
            (RegKind::Sz, None) => "REG_SZ <missing>".to_string(),
        }
    }

    /// Whether an existing value is acceptable for an expected value: marker
    /// entries accept any empty non-string value; string values must match
    /// exactly.
    pub fn satisfied_by(&self, actual: &RegValue) -> bool {
        match self.kind {
            RegKind::None => actual.text.is_none(),
            RegKind::Sz => actual == self,
            RegKind::Other => false,
        }
    }
}

/// Minimal registry interface used by the Windows shell integration.
///
/// Keys are relative to `HKEY_CURRENT_USER` (for example
/// `Software\Classes\*\shell\Tuckvyn`). The empty value name is the default
/// value.
pub trait Registry {
    /// Reads a value; `Ok(None)` when the key or value does not exist.
    fn get_value(&self, key: &str, name: &str) -> Result<Option<RegValue>, ShellError>;

    /// Writes a value, creating the key when needed. Returns `true` when the
    /// stored data changed.
    fn set_value(&mut self, key: &str, name: &str, value: &RegValue) -> Result<bool, ShellError>;

    /// Deletes a single value. Returns `true` when it existed.
    fn delete_value(&mut self, key: &str, name: &str) -> Result<bool, ShellError>;

    /// Deletes a key and all of its subkeys and values. Returns `true` when
    /// anything existed.
    fn delete_tree(&mut self, key: &str) -> Result<bool, ShellError>;

    /// Deletes a key only when it has no subkeys and no values. Returns `true`
    /// when it was deleted.
    fn delete_key_if_empty(&mut self, key: &str) -> Result<bool, ShellError>;

    /// Whether the key itself exists.
    fn key_exists(&self, key: &str) -> Result<bool, ShellError>;

    /// Names of the direct subkeys of `key`.
    fn subkeys(&self, key: &str) -> Result<Vec<String>, ShellError>;

    /// Names of the values of `key`.
    fn value_names(&self, key: &str) -> Result<Vec<String>, ShellError>;
}

fn normalize_key(key: &str) -> String {
    key.trim_end_matches('\\').to_string()
}

/// In-memory registry used by unit tests. Keys are case-sensitive here; the
/// Windows backend is case-insensitive like the real registry.
#[derive(Debug, Default, Clone)]
pub struct MemoryRegistry {
    keys: BTreeMap<String, BTreeMap<String, RegValue>>,
}

impl MemoryRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    fn ensure_key(&mut self, key: &str) -> bool {
        let key = normalize_key(key);
        let mut created_self = false;
        let mut prefix = String::new();
        for (index, segment) in key.split('\\').enumerate() {
            if index > 0 {
                prefix.push('\\');
            }
            prefix.push_str(segment);
            if !self.keys.contains_key(&prefix) {
                self.keys.insert(prefix.clone(), BTreeMap::new());
                if prefix == key {
                    created_self = true;
                }
            }
        }
        created_self
    }

    /// All keys currently stored (test helper).
    pub fn keys(&self) -> Vec<String> {
        self.keys.keys().cloned().collect()
    }
}

impl Registry for MemoryRegistry {
    fn get_value(&self, key: &str, name: &str) -> Result<Option<RegValue>, ShellError> {
        Ok(self
            .keys
            .get(&normalize_key(key))
            .and_then(|values| values.get(name))
            .cloned())
    }

    fn set_value(&mut self, key: &str, name: &str, value: &RegValue) -> Result<bool, ShellError> {
        let key = normalize_key(key);
        self.ensure_key(&key);
        let values = self.keys.get_mut(&key).expect("key was just ensured");
        let changed = values.get(name) != Some(value);
        if changed {
            values.insert(name.to_string(), value.clone());
        }
        Ok(changed)
    }

    fn delete_value(&mut self, key: &str, name: &str) -> Result<bool, ShellError> {
        let key = normalize_key(key);
        Ok(self
            .keys
            .get_mut(&key)
            .map(|values| values.remove(name).is_some())
            .unwrap_or(false))
    }

    fn delete_tree(&mut self, key: &str) -> Result<bool, ShellError> {
        let key = normalize_key(key);
        let prefix = format!("{key}\\");
        let doomed: Vec<String> = self
            .keys
            .keys()
            .filter(|k| *k == &key || k.starts_with(&prefix))
            .cloned()
            .collect();
        for k in &doomed {
            self.keys.remove(k);
        }
        Ok(!doomed.is_empty())
    }

    fn delete_key_if_empty(&mut self, key: &str) -> Result<bool, ShellError> {
        let key = normalize_key(key);
        let Some(values) = self.keys.get(&key) else {
            return Ok(false);
        };
        if !values.is_empty() {
            return Ok(false);
        }
        let prefix = format!("{key}\\");
        if self.keys.keys().any(|k| k.starts_with(&prefix)) {
            return Ok(false);
        }
        self.keys.remove(&key);
        Ok(true)
    }

    fn key_exists(&self, key: &str) -> Result<bool, ShellError> {
        Ok(self.keys.contains_key(&normalize_key(key)))
    }

    fn subkeys(&self, key: &str) -> Result<Vec<String>, ShellError> {
        let key = normalize_key(key);
        let prefix = format!("{key}\\");
        Ok(self
            .keys
            .keys()
            .filter_map(|k| k.strip_prefix(&prefix))
            .filter(|rest| !rest.contains('\\'))
            .map(str::to_string)
            .collect())
    }

    fn value_names(&self, key: &str) -> Result<Vec<String>, ShellError> {
        Ok(self
            .keys
            .get(&normalize_key(key))
            .map(|values| values.keys().cloned().collect())
            .unwrap_or_default())
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_PATH_NOT_FOUND,
        ERROR_SUCCESS,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_NONE, REG_OPTION_NON_VOLATILE,
        REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW,
        RegDeleteValueW, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW, RegQueryInfoKeyW,
        RegQueryValueExW, RegSetValueExW,
    };

    use super::{RegKind, RegValue, Registry};
    use crate::ShellError;

    /// Real registry backend restricted to `HKEY_CURRENT_USER`.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct WindowsRegistry;

    impl WindowsRegistry {
        pub fn new() -> Self {
            Self
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn error_message(code: u32) -> String {
        std::io::Error::from_raw_os_error(code as i32).to_string()
    }

    fn reg_error(op: &'static str, key: &str, code: u32) -> ShellError {
        ShellError::Registry {
            op,
            key: key.to_string(),
            code,
            message: error_message(code),
        }
    }

    fn open_key(path: &str, access: REG_SAM_FLAGS) -> Result<Option<HKEY>, ShellError> {
        let wpath = wide(path);
        let mut hkey: HKEY = std::ptr::null_mut();
        let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, wpath.as_ptr(), 0, access, &mut hkey) };
        if rc == ERROR_FILE_NOT_FOUND || rc == ERROR_PATH_NOT_FOUND {
            return Ok(None);
        }
        if rc != ERROR_SUCCESS {
            return Err(reg_error("RegOpenKeyExW", path, rc));
        }
        Ok(Some(hkey))
    }

    fn create_key(path: &str) -> Result<HKEY, ShellError> {
        let wpath = wide(path);
        let mut hkey: HKEY = std::ptr::null_mut();
        let mut disposition: u32 = 0;
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wpath.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                &mut disposition,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(reg_error("RegCreateKeyExW", path, rc));
        }
        Ok(hkey)
    }

    struct KeyGuard(HKEY);

    impl Drop for KeyGuard {
        fn drop(&mut self) {
            unsafe {
                RegCloseKey(self.0);
            }
        }
    }

    fn decode(ty: REG_VALUE_TYPE, data: &[u8]) -> RegValue {
        if ty == REG_SZ {
            let (pairs, _) = data.as_chunks::<2>();
            let mut units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
            while units.last() == Some(&0) {
                units.pop();
            }
            RegValue {
                kind: RegKind::Sz,
                text: Some(String::from_utf16_lossy(&units)),
            }
        } else if ty == REG_NONE {
            RegValue {
                kind: RegKind::None,
                text: None,
            }
        } else {
            RegValue {
                kind: RegKind::Other,
                text: None,
            }
        }
    }

    impl Registry for WindowsRegistry {
        fn get_value(&self, key: &str, name: &str) -> Result<Option<RegValue>, ShellError> {
            let Some(hkey) = open_key(key, KEY_READ)? else {
                return Ok(None);
            };
            let guard = KeyGuard(hkey);
            let wname = wide(name);
            let mut ty: REG_VALUE_TYPE = 0;
            let mut size: u32 = 0;
            let rc = unsafe {
                RegQueryValueExW(
                    guard.0,
                    wname.as_ptr(),
                    std::ptr::null(),
                    &mut ty,
                    std::ptr::null_mut(),
                    &mut size,
                )
            };
            if rc == ERROR_FILE_NOT_FOUND {
                return Ok(None);
            }
            if rc != ERROR_SUCCESS {
                return Err(reg_error("RegQueryValueExW", key, rc));
            }
            let mut buffer = vec![0u8; size as usize];
            let mut size2 = size;
            let rc = unsafe {
                RegQueryValueExW(
                    guard.0,
                    wname.as_ptr(),
                    std::ptr::null(),
                    &mut ty,
                    if buffer.is_empty() {
                        std::ptr::null_mut()
                    } else {
                        buffer.as_mut_ptr()
                    },
                    &mut size2,
                )
            };
            if rc != ERROR_SUCCESS {
                return Err(reg_error("RegQueryValueExW", key, rc));
            }
            buffer.truncate(size2 as usize);
            Ok(Some(decode(ty, &buffer)))
        }

        fn set_value(
            &mut self,
            key: &str,
            name: &str,
            value: &RegValue,
        ) -> Result<bool, ShellError> {
            if let Some(existing) = self.get_value(key, name)?
                && existing == *value
            {
                return Ok(false);
            }
            let (ty, data): (REG_VALUE_TYPE, Vec<u8>) = match (value.kind, &value.text) {
                (RegKind::Sz, Some(text)) => {
                    let mut bytes = Vec::with_capacity((text.len() + 1) * 2);
                    for unit in text.encode_utf16().chain(std::iter::once(0)) {
                        bytes.extend_from_slice(&unit.to_le_bytes());
                    }
                    (REG_SZ, bytes)
                }
                (RegKind::None, _) => (REG_NONE, Vec::new()),
                _ => {
                    return Err(ShellError::Usage(format!(
                        "cannot write unsupported registry value kind to HKCU\\{key}\\{name}"
                    )));
                }
            };
            let hkey = create_key(key)?;
            let guard = KeyGuard(hkey);
            let wname = wide(name);
            let rc = unsafe {
                RegSetValueExW(
                    guard.0,
                    wname.as_ptr(),
                    0,
                    ty,
                    if data.is_empty() {
                        std::ptr::null()
                    } else {
                        data.as_ptr()
                    },
                    data.len() as u32,
                )
            };
            if rc != ERROR_SUCCESS {
                return Err(reg_error("RegSetValueExW", key, rc));
            }
            Ok(true)
        }

        fn delete_value(&mut self, key: &str, name: &str) -> Result<bool, ShellError> {
            let Some(hkey) = open_key(key, KEY_READ | KEY_WRITE)? else {
                return Ok(false);
            };
            let guard = KeyGuard(hkey);
            let wname = wide(name);
            let rc = unsafe { RegDeleteValueW(guard.0, wname.as_ptr()) };
            if rc == ERROR_FILE_NOT_FOUND {
                return Ok(false);
            }
            if rc != ERROR_SUCCESS {
                return Err(reg_error("RegDeleteValueW", key, rc));
            }
            Ok(true)
        }

        fn delete_tree(&mut self, key: &str) -> Result<bool, ShellError> {
            let wkey = wide(key);
            let rc = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wkey.as_ptr()) };
            if rc == ERROR_FILE_NOT_FOUND || rc == ERROR_PATH_NOT_FOUND {
                return Ok(false);
            }
            if rc != ERROR_SUCCESS {
                return Err(reg_error("RegDeleteTreeW", key, rc));
            }
            Ok(true)
        }

        fn delete_key_if_empty(&mut self, key: &str) -> Result<bool, ShellError> {
            let Some(hkey) = open_key(key, KEY_READ)? else {
                return Ok(false);
            };
            let mut subkeys: u32 = 0;
            let mut values: u32 = 0;
            let rc = unsafe {
                RegQueryInfoKeyW(
                    hkey,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    &mut subkeys,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &mut values,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            unsafe {
                RegCloseKey(hkey);
            }
            if rc != ERROR_SUCCESS {
                return Err(reg_error("RegQueryInfoKeyW", key, rc));
            }
            if subkeys != 0 || values != 0 {
                return Ok(false);
            }
            self.delete_tree(key)
        }

        fn key_exists(&self, key: &str) -> Result<bool, ShellError> {
            Ok(open_key(key, KEY_READ)?.is_some())
        }

        fn subkeys(&self, key: &str) -> Result<Vec<String>, ShellError> {
            let Some(hkey) = open_key(key, KEY_READ)? else {
                return Ok(Vec::new());
            };
            let guard = KeyGuard(hkey);
            let mut names = Vec::new();
            let mut index: u32 = 0;
            loop {
                let mut buffer = [0u16; 256];
                let mut length: u32 = buffer.len() as u32;
                let rc = unsafe {
                    RegEnumKeyExW(
                        guard.0,
                        index,
                        buffer.as_mut_ptr(),
                        &mut length,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    )
                };
                if rc == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if rc != ERROR_SUCCESS {
                    return Err(reg_error("RegEnumKeyExW", key, rc));
                }
                names.push(String::from_utf16_lossy(&buffer[..length as usize]));
                index += 1;
            }
            Ok(names)
        }

        fn value_names(&self, key: &str) -> Result<Vec<String>, ShellError> {
            let Some(hkey) = open_key(key, KEY_READ)? else {
                return Ok(Vec::new());
            };
            let guard = KeyGuard(hkey);
            let mut names = Vec::new();
            let mut index: u32 = 0;
            loop {
                let mut buffer = [0u16; 16384];
                let mut length: u32 = buffer.len() as u32;
                let rc = unsafe {
                    RegEnumValueW(
                        guard.0,
                        index,
                        buffer.as_mut_ptr(),
                        &mut length,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    )
                };
                if rc == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if rc == ERROR_MORE_DATA {
                    index += 1;
                    continue;
                }
                if rc != ERROR_SUCCESS {
                    return Err(reg_error("RegEnumValueW", key, rc));
                }
                names.push(String::from_utf16_lossy(&buffer[..length as usize]));
                index += 1;
            }
            Ok(names)
        }
    }
}

#[cfg(windows)]
pub use win::WindowsRegistry;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_registry_tracks_changes_and_cleanup() {
        let mut reg = MemoryRegistry::new();
        assert_eq!(reg.get_value(r"A\B\C", "").unwrap(), None);
        assert!(reg.set_value(r"A\B\C", "", &RegValue::sz("x")).unwrap());
        assert!(!reg.set_value(r"A\B\C", "", &RegValue::sz("x")).unwrap());
        assert!(reg.set_value(r"A\B\C", "", &RegValue::sz("y")).unwrap());
        assert_eq!(
            reg.get_value(r"A\B\C", "").unwrap(),
            Some(RegValue::sz("y"))
        );
        assert!(reg.key_exists(r"A\B").unwrap());
        assert!(reg.key_exists(r"A\B\C").unwrap());
        assert_eq!(reg.subkeys(r"A\B").unwrap(), vec!["C".to_string()]);
        assert_eq!(reg.value_names(r"A\B\C").unwrap(), vec!["".to_string()]);
        // Non-empty keys are not pruned.
        assert!(!reg.delete_key_if_empty(r"A\B\C").unwrap());
        assert!(!reg.delete_key_if_empty(r"A\B").unwrap());
        assert!(reg.delete_value(r"A\B\C", "").unwrap());
        assert!(!reg.delete_value(r"A\B\C", "").unwrap());
        assert!(reg.delete_key_if_empty(r"A\B\C").unwrap());
        assert!(reg.delete_key_if_empty(r"A\B").unwrap());
        assert!(!reg.key_exists(r"A\B").unwrap());
        assert!(reg.key_exists("A").unwrap());
    }

    #[test]
    fn memory_registry_delete_tree_removes_descendants_only() {
        let mut reg = MemoryRegistry::new();
        reg.set_value(r"Root\X\a", "v", &RegValue::sz("1")).unwrap();
        reg.set_value(r"Root\X\b\c", "v", &RegValue::sz("1"))
            .unwrap();
        reg.set_value(r"Root\XY", "v", &RegValue::sz("1")).unwrap();
        assert!(reg.delete_tree(r"Root\X").unwrap());
        assert!(!reg.key_exists(r"Root\X").unwrap());
        assert!(!reg.key_exists(r"Root\X\a").unwrap());
        assert!(!reg.key_exists(r"Root\X\b\c").unwrap());
        assert!(reg.key_exists(r"Root\XY").unwrap());
        assert!(!reg.delete_tree(r"Root\X").unwrap());
    }

    #[test]
    fn reg_value_satisfied_by_marker_and_exact_strings() {
        let marker = RegValue::empty();
        assert!(marker.satisfied_by(&RegValue::empty()));
        assert!(!marker.satisfied_by(&RegValue::sz("")));
        let text = RegValue::sz("abc");
        assert!(text.satisfied_by(&RegValue::sz("abc")));
        assert!(!text.satisfied_by(&RegValue::sz("abd")));
        assert!(!text.satisfied_by(&RegValue::empty()));
    }
}

//! Persistent role and ownership metadata for the three-tier user model.
//!
//! Two small JSON files live next to the YAML config:
//! - `dufs-roles.json` maps username -> "admin" | "user". It exists because
//!   both roles need read-write auth rules (normal users must be able to
//!   upload/create), so the role can no longer be derived from the rule.
//! - `dufs-owners.json` maps normalized relative path -> owner username,
//!   which lets normal users delete/move/overwrite only their own items.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

pub const ROLE_ADMIN: &str = "admin";
pub const ROLE_USER: &str = "user";

#[derive(Debug, Default, Serialize, Deserialize)]
struct RolesFile {
    #[serde(default)]
    roles: BTreeMap<String, String>,
}

#[derive(Debug)]
pub struct RoleStore {
    path: PathBuf,
    roles: RwLock<BTreeMap<String, String>>,
}

impl RoleStore {
    pub fn new(path: PathBuf) -> Result<Self> {
        let roles = load_json::<RolesFile>(&path)?.roles;
        Ok(Self {
            path,
            roles: RwLock::new(roles),
        })
    }

    /// Explicit role from the store; `None` when the user has no entry and
    /// the caller should fall back to the auth-rule heuristic.
    pub fn role_of(&self, username: &str) -> Option<String> {
        self.roles.read().unwrap().get(username).cloned()
    }

    pub fn set(&self, username: &str, role: &str) -> Result<()> {
        self.roles
            .write()
            .unwrap()
            .insert(username.to_string(), role.to_string());
        self.save()
    }

    pub fn remove(&self, username: &str) -> Result<()> {
        self.roles.write().unwrap().remove(username);
        self.save()
    }

    fn save(&self) -> Result<()> {
        let roles = self.roles.read().unwrap().clone();
        save_json(&self.path, &RolesFile { roles })
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct OwnersFile {
    #[serde(default)]
    owners: BTreeMap<String, String>,
}

#[derive(Debug)]
pub struct OwnerStore {
    path: PathBuf,
    owners: RwLock<BTreeMap<String, String>>,
}

impl OwnerStore {
    pub fn new(path: PathBuf) -> Result<Self> {
        let owners = load_json::<OwnersFile>(&path)?.owners;
        Ok(Self {
            path,
            owners: RwLock::new(owners),
        })
    }

    /// Owner of `rel_path` (normalized: leading `/`, trailing `/` for dirs).
    pub fn owner_of(&self, rel_path: &str) -> Option<String> {
        self.owners.read().unwrap().get(rel_path).cloned()
    }

    pub fn set_owner(&self, rel_path: &str, owner: &str) -> Result<()> {
        self.owners
            .write()
            .unwrap()
            .insert(rel_path.to_string(), owner.to_string());
        self.save()
    }

    /// Drop the entry for a deleted path, including everything below it
    /// when the path is a directory.
    pub fn remove(&self, rel_path: &str) -> Result<()> {
        let mut owners = self.owners.write().unwrap();
        owners.remove(rel_path);
        if rel_path.ends_with('/') {
            owners.retain(|key, _| !key.starts_with(rel_path));
        }
        drop(owners);
        self.save()
    }

    /// Move ownership records after a rename/move, covering the subtree.
    pub fn transfer(&self, old_rel: &str, new_rel: &str) -> Result<()> {
        let mut owners = self.owners.write().unwrap();
        let moved: Vec<(String, String)> = owners
            .iter()
            .filter(|(key, _)| key.as_str() == old_rel || key.starts_with(old_rel))
            .map(|(key, owner)| (key.clone(), owner.clone()))
            .collect();
        for (key, _) in &moved {
            owners.remove(key);
        }
        for (key, owner) in moved {
            let suffix = &key[old_rel.len()..];
            owners.insert(format!("{new_rel}{suffix}"), owner);
        }
        drop(owners);
        self.save()
    }

    fn save(&self) -> Result<()> {
        let owners = self.owners.read().unwrap().clone();
        save_json(&self.path, &OwnersFile { owners })
    }
}

fn load_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T> {
    match fs::read_to_string(path) {
        Ok(contents) => {
            serde_json::from_str(&contents).with_context(|| format!("无法解析 {}", path.display()))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(err) => Err(err).with_context(|| format!("无法读取 {}", path.display())),
    }
}

fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_string_pretty(value)?)
        .with_context(|| format!("无法写入 {}", temp.display()))?;
    fs::rename(&temp, path).with_context(|| format!("无法写入 {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_roundtrip() {
        let temp = assert_fs::TempDir::new().unwrap();
        let store = RoleStore::new(temp.path().join("roles.json")).unwrap();
        assert_eq!(store.role_of("admin"), None);
        store.set("admin", ROLE_ADMIN).unwrap();
        store.set("viewer", ROLE_USER).unwrap();
        assert_eq!(store.role_of("viewer").as_deref(), Some(ROLE_USER));
        let reloaded = RoleStore::new(temp.path().join("roles.json")).unwrap();
        assert_eq!(reloaded.role_of("admin").as_deref(), Some(ROLE_ADMIN));
        reloaded.remove("admin").unwrap();
        assert_eq!(reloaded.role_of("admin"), None);
    }

    #[test]
    fn owners_subtree_operations() {
        let temp = assert_fs::TempDir::new().unwrap();
        let store = OwnerStore::new(temp.path().join("owners.json")).unwrap();
        store.set_owner("/docs/", "alice").unwrap();
        store.set_owner("/docs/a.txt", "alice").unwrap();
        store.set_owner("/b.txt", "bob").unwrap();
        store.transfer("/docs/", "/docs2/").unwrap();
        assert_eq!(store.owner_of("/docs2/a.txt").as_deref(), Some("alice"));
        assert_eq!(store.owner_of("/docs/"), None);
        store.remove("/docs2/").unwrap();
        assert_eq!(store.owner_of("/docs2/a.txt"), None);
        assert_eq!(store.owner_of("/b.txt").as_deref(), Some("bob"));
    }
}

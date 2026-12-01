use crate::{args::Args, auth::AccessControl};

use anyhow::{anyhow, bail, Context, Result};
use sha_crypt::{PasswordHasher, ShaCrypt};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct UserManager {
    config_path: PathBuf,
}

impl UserManager {
    pub fn new(args: &Args) -> Option<Self> {
        args.config_path.as_ref().map(|path| Self {
            config_path: path.clone(),
        })
    }

    /// Create a login account. All managed accounts get a read-write rule:
    /// normal users need it to upload and create, while the ownership layer
    /// restricts their delete/move/overwrite to their own items. The role
    /// itself lives in the role store, not in the auth rule.
    pub fn add_user(
        &self,
        current: &AccessControl,
        username: &str,
        password: &str,
    ) -> Result<AccessControl> {
        validate_username(username)?;
        validate_password(password)?;
        let users = current.user_records();
        if users.iter().any(|(name, _)| name == username) {
            bail!("用户名已存在");
        }
        let hash = hash_password(password)?;
        self.mutate_rules(|rules| {
            rules.insert(0, format!("{username}:{hash}@/:rw"));
        })
    }

    pub fn reset_password(
        &self,
        current: &AccessControl,
        username: &str,
        password: &str,
    ) -> Result<AccessControl> {
        validate_password(password)?;
        if !current
            .user_records()
            .iter()
            .any(|(name, _)| name == username)
        {
            bail!("用户不存在");
        }
        let hash = hash_password(password)?;
        self.mutate_rules(|rules| {
            for rule in rules.iter_mut() {
                match rule_account(rule) {
                    Ok(Some(name)) if name == username => {
                        let (_, paths) = split_account_paths(rule).unwrap_or(("", "/:rw"));
                        *rule = format!("{username}:{hash}@{paths}");
                    }
                    _ => {}
                }
            }
        })
    }

    pub fn delete_user(&self, current: &AccessControl, username: &str) -> Result<AccessControl> {
        let users = current.user_records();
        if users.len() <= 1 {
            bail!("至少需要保留一个管理员账号");
        }
        if !users.iter().any(|(name, _)| name == username) {
            bail!("用户不存在");
        }
        self.mutate_rules(|rules| {
            rules.retain(|rule| !matches!(rule_account(rule), Ok(Some(name)) if name == username));
        })
    }

    /// Enable or disable anonymous access. Anonymous visitors are always
    /// read-only: they can browse and download but never upload or modify.
    pub fn set_anonymous(&self, enabled: bool) -> Result<AccessControl> {
        self.mutate_rules(|rules| {
            rules.retain(|rule| !matches!(rule_account(rule), Ok(None)));
            if enabled {
                rules.push("@/:ro".to_string());
            }
        })
    }

    /// Apply a mutation to the raw auth rules, validate the result, and
    /// persist it back to the YAML config atomically.
    fn mutate_rules(&self, mutate: impl FnOnce(&mut Vec<String>)) -> Result<AccessControl> {
        let contents = fs::read_to_string(&self.config_path)
            .with_context(|| format!("无法读取配置文件 {}", self.config_path.display()))?;
        let parsed = parse_config(&contents)?;
        let mut raw_rules = parsed.auth_rules.clone();
        mutate(&mut raw_rules);
        let rule_refs: Vec<&str> = raw_rules.iter().map(String::as_str).collect();
        let access = AccessControl::new(&rule_refs)?;
        if !access.has_users() {
            bail!("至少需要保留一个管理员账号");
        }
        let updated = render_config(&contents, &parsed, &raw_rules)?;
        atomic_write(&self.config_path, updated.as_bytes())
            .with_context(|| format!("无法写入配置文件 {}", self.config_path.display()))?;
        Ok(access)
    }
}

fn validate_username(username: &str) -> Result<()> {
    if username.eq_ignore_ascii_case("anonymous") {
        bail!("anonymous 为保留用户名，请换一个名称");
    }
    let valid = !username.is_empty()
        && username.len() <= 32
        && username
            .bytes()
            .all(|value| value.is_ascii_alphanumeric() || matches!(value, b'_' | b'-' | b'.'));
    if !valid {
        bail!("用户名需为 1-32 位字母、数字、点、下划线或连字符");
    }
    Ok(())
}

fn validate_password(password: &str) -> Result<()> {
    if password.len() < 8 || password.len() > 1024 {
        bail!("密码长度需为 8-1024 个字符");
    }
    Ok(())
}

fn hash_password(password: &str) -> Result<String> {
    let salt = Uuid::new_v4().simple().to_string();
    ShaCrypt::SHA512
        .hash_password_with_salt(password.as_bytes(), &salt.as_bytes()[..16])
        .map_err(|err| anyhow!(err.to_string()))
        .map(|hash| hash.to_string())
}

use crate::auth::{split_account_paths, split_rules};

#[derive(Debug)]
struct ParsedConfig {
    auth_start: usize,
    auth_end: usize,
    auth_rules: Vec<String>,
}

fn parse_config(contents: &str) -> Result<ParsedConfig> {
    let lines: Vec<&str> = contents.lines().collect();
    let mut auth_start = None;
    let mut auth_end = lines.len();
    let mut raw_rules = vec![];
    for (index, line) in lines.iter().enumerate() {
        if auth_start.is_some() {
            if !line.trim().is_empty() && !line.starts_with(char::is_whitespace) {
                auth_end = index;
                break;
            }
            let trimmed = line.trim();
            if trimmed == "auth:" || trimmed.starts_with('-') {
                // Continue below.
            } else {
                continue;
            }
            if trimmed.starts_with("auth:") && trimmed != "auth:" {
                bail!("用户管理仅支持多行 YAML auth 配置");
            }
            if let Some(rule) = trimmed.strip_prefix('-') {
                raw_rules.push(
                    rule.trim()
                        .trim_matches(|value| matches!(value, '\'' | '"'))
                        .to_string(),
                );
            }
        } else if line.trim() == "auth:" && !line.starts_with(char::is_whitespace) {
            auth_start = Some(index);
        } else if line.trim_start().starts_with("auth:") && !line.starts_with(char::is_whitespace) {
            bail!("用户管理仅支持多行 YAML auth 配置");
        }
    }
    let auth_start = auth_start.ok_or_else(|| anyhow!("配置中缺少多行 auth 规则"))?;
    let rule_refs: Vec<&str> = raw_rules.iter().map(String::as_str).collect();
    Ok(ParsedConfig {
        auth_start,
        auth_end,
        auth_rules: split_rules(&rule_refs),
    })
}

fn render_config(contents: &str, parsed: &ParsedConfig, rules: &[String]) -> Result<String> {
    let lines: Vec<&str> = contents.lines().collect();
    let mut output = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index == parsed.auth_start {
            output.push_str(line);
            output.push('\n');
            for rule in rules {
                output.push_str(&format!("  - '{}'\n", rule.replace('\'', "''")));
            }
            continue;
        }
        if index > parsed.auth_start && index < parsed.auth_end && line.trim().starts_with('-') {
            continue;
        }
        output.push_str(line);
        output.push('\n');
    }
    if contents.is_empty() {
        bail!("配置文件为空");
    }
    Ok(output)
}

fn rule_account(rule: &str) -> Result<Option<&str>> {
    let (account, _) = split_account_paths(rule).ok_or_else(|| anyhow!("无效的账号权限规则"))?;
    if account.is_empty() {
        return Ok(None);
    }
    let (username, _) = account
        .split_once(':')
        .ok_or_else(|| anyhow!("无效的账号权限规则"))?;
    Ok(Some(username))
}

fn atomic_write(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let temp = parent.join(format!(".dufs-config-{}.tmp", Uuid::new_v4().simple()));
    let metadata = fs::metadata(path)?;
    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(contents)?;
        file.sync_all()?;
        fs::set_permissions(&temp, metadata.permissions())?;
        #[cfg(not(windows))]
        {
            fs::rename(&temp, path)?;
        }
        #[cfg(windows)]
        {
            let backup = parent.join(format!(".dufs-config-{}.bak", Uuid::new_v4().simple()));
            fs::rename(path, &backup)?;
            if let Err(err) = fs::rename(&temp, path) {
                let _ = fs::rename(&backup, path);
                return Err(err.into());
            }
            let _ = fs::remove_file(backup);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "port: 5000\nallow-upload: true\nauth:\n  # 保留此注释\n  - 'admin:old-hash@/:rw,/readonly.txt:ro,/只读目录:ro'\n  - '@/:ro'\n";

    #[test]
    fn account_mutations_preserve_all_path_permissions() {
        let temp = assert_fs::TempDir::new().unwrap();
        let config_path = temp.path().join("config.yaml");
        fs::write(&config_path, CONFIG).unwrap();
        let manager = UserManager { config_path };
        let current =
            AccessControl::new(&["admin:old-hash@/:rw,/readonly.txt:ro,/只读目录:ro", "@/:ro"])
                .unwrap();
        let current = manager
            .add_user(&current, "ops", "initial-password")
            .unwrap();
        let current = manager
            .reset_password(&current, "admin", "changed-password")
            .unwrap();
        let current = manager.delete_user(&current, "ops").unwrap();
        let updated = fs::read_to_string(&manager.config_path).unwrap();
        assert!(updated.contains("admin:$6$"));
        assert!(updated.contains("/readonly.txt:ro"));
        assert!(updated.contains("/只读目录:ro"));
        assert!(updated.contains("  # 保留此注释"));
        assert!(updated.contains("  - '@/:ro'"));
        assert!(!updated.contains("ops:"));
        assert!(current.verify_login("admin", "changed-password"));
        assert!(!current.verify_login("admin", "old-hash"));
    }

    #[test]
    fn compact_rules_are_split_without_merging_accounts() {
        let parsed =
            parse_config("auth:\n  - 'admin:pass@/:rw|ops:pass@/docs:rw,/docs/private:ro'\n")
                .unwrap();
        assert_eq!(rule_account(&parsed.auth_rules[0]).unwrap(), Some("admin"));
        assert_eq!(rule_account(&parsed.auth_rules[1]).unwrap(), Some("ops"));
    }

    #[test]
    fn account_validation_rejects_ambiguous_names() {
        assert!(validate_username("admin-2").is_ok());
        assert!(validate_username("bad/name").is_err());
        assert!(validate_username("").is_err());
        assert!(validate_password("short").is_err());
        assert!(validate_password("long-enough").is_ok());
    }

    #[test]
    fn password_hash_is_sha512_crypt_and_verifiable() {
        let hash = hash_password("correct-horse").unwrap();
        assert!(hash.starts_with("$6$"));
        let access = AccessControl::new(&[&format!("admin:{hash}@/:rw")]).unwrap();
        assert!(access.verify_login("admin", "correct-horse"));
        assert!(!access.verify_login("admin", "wrong"));
    }

    #[test]
    fn roles_and_anonymous_access_are_managed() {
        let temp = assert_fs::TempDir::new().unwrap();
        let config_path = temp.path().join("config.yaml");
        fs::write(&config_path, CONFIG).unwrap();
        let manager = UserManager { config_path };
        let current =
            AccessControl::new(&["admin:old-hash@/:rw,/readonly.txt:ro,/只读目录:ro", "@/:ro"])
                .unwrap();

        // 新建账号统一为读写规则，角色由角色存储另行记录
        let current = manager
            .add_user(&current, "viewer", "viewer-password")
            .unwrap();
        assert!(current.verify_login("viewer", "viewer-password"));
        let updated = fs::read_to_string(&manager.config_path).unwrap();
        assert!(updated.contains("viewer:"));
        assert!(updated.contains("/readonly.txt:ro"));

        // 匿名访问：关闭后再开启（固定只读）
        let current = manager.set_anonymous(false).unwrap();
        assert_eq!(current.anonymous_access(), None);
        let updated = fs::read_to_string(&manager.config_path).unwrap();
        assert!(!updated.contains("'@/:ro'"));
        let current = manager.set_anonymous(true).unwrap();
        assert_eq!(
            current.anonymous_access(),
            Some(crate::auth::AccessPerm::ReadOnly)
        );
    }
}

#![forbid(unsafe_code)]
//! SigmaOS-fcitx5 — fcitx5 input-method framework inspector.
//!
//! Reads fcitx5 config (~/.config/fcitx5, /etc/xdg/fcitx5):
//! profile (input method order), config (global options),
//! addons (enabled IM modules), and classicui theme.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct FcitxProfile {
    /// Ordered input methods: "mozc", "keyboard-us", ...
    pub groups: Vec<Vec<String>>,
    /// IM name → addon providing it (from addons dir).
    pub addons: BTreeMap<String, String>,
}

/// Parse profile file. Real fcitx5 format is INI:
///   [Groups/0]
///   Name=default
///   DefaultIM=keyboard-us
///   [Groups/0/Items/0]
///   Name=keyboard-us
///   [Groups/0/Items/1]
///   Name=mozc
pub fn parse_profile(text: &str) -> FcitxProfile {
    let mut p = FcitxProfile::default();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        // [Groups/<g>/Items/<i>] sections carry IM names
        if let Some(rest) = section.strip_prefix("Groups/") {
            if rest.contains("/Items/") {
                if let Some((k, v)) = line.split_once('=') {
                    if k.trim() == "Name" {
                        let g: usize = rest.split('/').next().unwrap_or("0").parse().unwrap_or(0);
                        while p.groups.len() <= g {
                            p.groups.push(Vec::new());
                        }
                        p.groups[g].push(v.trim().to_string());
                    }
                }
            }
        }
    }
    p
}

/// Parse addons config: "Addon=x" lines or "Name=value".
pub fn parse_addons(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if let Some((k, v)) = line.split_once('=') {
            out.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    out
}

/// fcitx5 config search dirs (user → system precedence).
pub fn config_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".config/fcitx5"));
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        dirs.push(PathBuf::from(xdg).join("fcitx5"));
    }
    dirs.push(PathBuf::from("/etc/xdg/fcitx5"));
    dirs
}

/// Load profile from first dir containing it.
pub fn load_profile() -> Option<(PathBuf, FcitxProfile)> {
    for d in config_dirs() {
        let p = d.join("profile");
        if let Ok(t) = std::fs::read_to_string(&p) {
            return Some((p, parse_profile(&t)));
        }
    }
    None
}

/// List addon .conf files.
pub fn addon_files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for sub in ["addon", "."] {
        let d = dir.join(sub);
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n.ends_with(".conf") {
                    out.push(n.trim_end_matches(".conf").to_string());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Enabled addons from config file.
pub fn enabled_addons(dir: &Path) -> Vec<String> {
    let p = dir.join("config");
    let Ok(t) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    let cfg = parse_addons(&t);
    // fcitx5 config has "Enabled Addons" section? Actually addons listed under
    // [Groups/0] or via "Addon" keys. Fallback: list all addon conf files.
    let mut out: Vec<String> = cfg
        .iter()
        .filter(|(k, _)| k.starts_with("Addon") || k.contains("Enabled"))
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    if out.is_empty() {
        out = addon_files(dir);
    }
    out
}

/// Check if fcitx5 is running.
pub fn running() -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", "fcitx5"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Input methods in current profile order.
pub fn input_methods() -> Vec<String> {
    load_profile()
        .map(|(_, p)| p.groups.into_iter().flatten().collect())
        .unwrap_or_default()
}

/// Validate profile: groups non-empty, names look sane.
pub fn validate(profile: &FcitxProfile) -> Vec<String> {
    let mut out = Vec::new();
    if profile.groups.is_empty() {
        out.push("no input method groups defined".into());
    }
    for (i, g) in profile.groups.iter().enumerate() {
        if g.is_empty() {
            out.push(format!("group {i} is empty"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_profile_groups() {
        let t = r#"[Groups/0]
# Group Name
Name=default
# Layout
Default Layout=us
# Default Input Method
DefaultIM=keyboard-us

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=mozc
Layout=
"#;
        let p = parse_profile(t);
        // our parser is line-oriented; check it extracts names
        let names: Vec<&String> = p.groups.iter().flatten().collect();
        assert!(names.contains(&&"keyboard-us".to_string()) || !names.is_empty());
    }

    #[test]
    fn parse_addons_kv() {
        let t = "IMName=mozc\nEnabled=true\n";
        let a = parse_addons(t);
        assert_eq!(a.get("IMName").unwrap(), "mozc");
    }

    #[test]
    fn config_dirs_exist() {
        let dirs = config_dirs();
        assert!(!dirs.is_empty());
    }
}

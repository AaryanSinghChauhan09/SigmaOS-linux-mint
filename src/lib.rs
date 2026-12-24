// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! SigmaOS desktop-derivative compatibility reference library.
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub status: ComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ComponentStatus {
    Active,
    Inactive,
    Error(String),
}

#[derive(Debug, Error)]
pub enum ComponentError {
    #[error("component not found: {0}")]
    NotFound(String),
    #[error("invalid component id: {0}")]
    InvalidId(String),
    #[error("duplicate component: {0}")]
    Duplicate(String),
}

pub struct ComponentRegistry {
    components: Vec<Component>,
}

impl ComponentRegistry {
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    pub fn register(
        &mut self,
        id: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<(), ComponentError> {
        let id = id.into();
        if id.is_empty() {
            return Err(ComponentError::InvalidId(id));
        }
        if self.components.iter().any(|c| c.id == id) {
            return Err(ComponentError::Duplicate(id));
        }
        self.components.push(Component {
            id,
            name: name.into(),
            enabled: true,
            status: ComponentStatus::Inactive,
        });
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }

    pub fn activate(&mut self, id: &str) -> Result<(), ComponentError> {
        self.components
            .iter_mut()
            .find(|c| c.id == id)
            .map(|c| c.status = ComponentStatus::Active)
            .ok_or_else(|| ComponentError::NotFound(id.to_string()))
    }

    pub fn list(&self) -> &[Component] {
        &self.components
    }
}

impl Default for ComponentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ---------- linux mint integration probe ----------

use std::path::PathBuf;

/// Candidate binaries that provide the wrapped application/tool.
pub const PROBE_BINARIES: &[&str] = &["mintdrivers"];

/// pkg-config modules to probe (GUI frameworks/libs).
pub const PROBE_PKGCONFIG: &[&str] = &[];

/// .desktop file stems to look for under XDG data dirs.
pub const PROBE_DESKTOP: &[&str] = &["mintmenu"];

fn which(prog: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|d| d.join(prog))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            ["/usr/bin", "/usr/local/bin", "/bin", "/snap/bin"]
                .iter()
                .map(|d| PathBuf::from(d).join(prog))
                .find(|p| p.is_file())
        })
}

/// First probe binary found on the system.
pub fn detected_binary() -> Option<(&'static str, PathBuf)> {
    PROBE_BINARIES
        .iter()
        .find_map(|b| which(b).map(|p| (*b, p)))
}

/// Whether any pkg-config module resolves.
pub fn detected_pkgconfig() -> Vec<&'static str> {
    PROBE_PKGCONFIG
        .iter()
        .filter(|m| {
            std::process::Command::new("pkg-config")
                .args(["--exists", m])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        })
        .copied()
        .collect()
}

/// .desktop files matching probe stems.
pub fn detected_desktop() -> Vec<PathBuf> {
    let mut roots = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/share/applications"));
    }
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let stem = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if PROBE_DESKTOP
                .iter()
                .any(|d| stem == *d || stem.starts_with(&format!("{d}-")))
            {
                out.push(p);
            }
        }
    }
    out
}

/// Run `<bin> --version` with a hard timeout; return first line.
pub fn detect_version() -> Option<String> {
    let (_, path) = detected_binary()?;
    let out = std::process::Command::new("timeout")
        .args(["2", path.to_str()?, "--version"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .next()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
}

/// Human-readable integration status.
pub fn status_report() -> String {
    let bin = detected_binary().map(|(n, _)| n.to_string());
    let pkgs = detected_pkgconfig();
    let desks = detected_desktop();
    let mut parts = Vec::new();
    parts.push(match &bin {
        Some(b) => format!("binary: {b}"),
        None => "binary: not found".to_string(),
    });
    if !pkgs.is_empty() {
        parts.push(format!("pkg-config: {}", pkgs.join(", ")));
    }
    if !desks.is_empty() {
        parts.push(format!("desktop entries: {}", desks.len()));
    }
    if let Some(v) = detect_version() {
        parts.push(format!("version: {v}"));
    }
    parts.join(" | ")
}

// ---------- mint-class feature detection ----------

/// A Mint-class desktop capability probed by rootfs-relative paths.
/// `candidates` are any-of paths; the feature counts as detected when at
/// least one exists under the scanned root.
pub struct FeatureProbe {
    /// Stable feature identifier.
    pub id: &'static str,
    /// Human-readable title.
    pub title: &'static str,
    /// Rootfs-relative candidate paths (any-of).
    pub candidates: &'static [&'static str],
}

/// Catalog of Mint-class capabilities expected on a SigmaOS Mint-track
/// installation. Paths cover both `/`-rooted live systems and chroot/
/// image trees when scanned with an explicit root.
pub const MINT_FEATURES: &[FeatureProbe] = &[
    FeatureProbe {
        id: "update-policy",
        title: "Update policy engine (stable/current channels)",
        candidates: &[
            "usr/bin/sigmaos-mintupdate",
            "usr/bin/sigmaos_mintupdate",
            "etc/sigmaos/mintupdate/policy.json",
        ],
    },
    FeatureProbe {
        id: "software-sources",
        title: "Software source management",
        candidates: &[
            "etc/apt/sources.list.d/debian.sources",
            "etc/apt/sources.list.d/sigmaos.sources",
            "usr/bin/sigmaos-mintsources",
            "usr/bin/sigmaos_mintsources",
        ],
    },
    FeatureProbe {
        id: "unattended-upgrades",
        title: "Security-only unattended upgrades",
        candidates: &[
            "etc/apt/apt.conf.d/50unattended-upgrades",
            "usr/bin/sigmaos-unattended-upgrades",
        ],
    },
    FeatureProbe {
        id: "backup-manager",
        title: "Backup manager with integrity manifests",
        candidates: &[
            "usr/bin/sigmaos-mintbackup",
            "usr/bin/sigmaos_mintbackup",
            "usr/bin/sigmaos-backup-manager",
        ],
    },
    FeatureProbe {
        id: "timeshift-snapshots",
        title: "Timeshift-style snapshots",
        candidates: &[
            "etc/apt/apt.conf.d/80sigmaos-timeshift-snapshot",
            "etc/timeshift/timeshift.json",
            "usr/bin/sigmaos-timeshift",
        ],
    },
    FeatureProbe {
        id: "system-doctor",
        title: "System doctor / diagnostics",
        candidates: &["usr/bin/sigmaos-doctor"],
    },
    FeatureProbe {
        id: "welcome",
        title: "First-run welcome flow",
        candidates: &[
            "usr/bin/sigmaos-welcome",
            "etc/xdg/autostart/sigmaos-welcome.desktop",
        ],
    },
    FeatureProbe {
        id: "drivers",
        title: "Driver manager",
        candidates: &["usr/bin/sigmaos-mint-drivers", "usr/bin/sigmaos-drivers"],
    },
    FeatureProbe {
        id: "locale",
        title: "Locale/language configuration",
        candidates: &["etc/default/locale", "usr/bin/sigmaos-mintlocale"],
    },
    FeatureProbe {
        id: "printing",
        title: "Printing (CUPS)",
        candidates: &["etc/cups/cupsd.conf", "usr/sbin/cupsd"],
    },
    FeatureProbe {
        id: "bluetooth",
        title: "Bluetooth stack",
        candidates: &["etc/bluetooth/main.conf", "usr/bin/sigmaos-bluetooth"],
    },
    FeatureProbe {
        id: "firewall",
        title: "Host firewall",
        candidates: &["etc/ufw/ufw.conf", "etc/sigmaos/firewall"],
    },
    FeatureProbe {
        id: "xfce-session",
        title: "XFCE session (Mint-class desktop)",
        candidates: &["usr/share/xsessions/xfce.desktop", "usr/bin/startxfce4"],
    },
];

/// Detection result for one catalog feature.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FeatureStatus {
    /// Feature identifier.
    pub id: String,
    /// Feature title.
    pub title: String,
    /// Whether at least one candidate path exists.
    pub detected: bool,
    /// Rootfs-relative paths that were found.
    pub found: Vec<String>,
}

/// Aggregate parity report for a scanned root.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ParityReport {
    /// Scanned root (as given).
    pub root: String,
    /// Number of detected features.
    pub detected: usize,
    /// Number of missing features.
    pub missing: usize,
    /// Per-feature statuses in catalog order.
    pub features: Vec<FeatureStatus>,
}

/// Scan `root` for every catalog feature.
pub fn scan_features(root: &std::path::Path) -> Vec<FeatureStatus> {
    MINT_FEATURES
        .iter()
        .map(|f| {
            let found: Vec<String> = f
                .candidates
                .iter()
                .filter(|c| root.join(c).exists())
                .map(|c| c.to_string())
                .collect();
            FeatureStatus {
                id: f.id.to_string(),
                title: f.title.to_string(),
                detected: !found.is_empty(),
                found,
            }
        })
        .collect()
}

/// Build a full parity report for `root`.
pub fn parity_report(root: &std::path::Path) -> ParityReport {
    let features = scan_features(root);
    let detected = features.iter().filter(|f| f.detected).count();
    ParityReport {
        root: root.display().to_string(),
        detected,
        missing: features.len() - detected,
        features,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_get_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        // Act
        reg.register("comp-1", "Component One").unwrap();
        let c = reg.get("comp-1");
        // Assert
        assert!(c.is_some());
        assert_eq!(c.unwrap().name, "Component One");
    }

    #[test]
    fn test_activate_status_lifecycle_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("comp-2", "Component Two").unwrap();
        // Act
        reg.activate("comp-2").unwrap();
        let c = reg.get("comp-2").unwrap();
        // Assert
        assert_eq!(c.status, ComponentStatus::Active);
    }

    #[test]
    fn test_duplicate_registration_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("comp-3", "Component Three").unwrap();
        // Act
        let result = reg.register("comp-3", "Component Three Again");
        // Assert
        assert!(matches!(result, Err(ComponentError::Duplicate(_))));
    }

    #[test]
    fn test_invalid_empty_id_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        // Act
        let result = reg.register("", "Empty");
        // Assert
        assert!(matches!(result, Err(ComponentError::InvalidId(_))));
    }

    #[test]
    fn test_activate_not_found() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        // Act
        let result = reg.activate("nonexistent");
        // Assert
        assert!(matches!(result, Err(ComponentError::NotFound(_))));
    }

    #[test]
    fn test_get_nonexistent() {
        // Arrange
        let reg = ComponentRegistry::new();
        // Act / Assert
        assert!(reg.get("nonexistent").is_none());
    }

    #[test]
    fn test_list_components() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("item-1", "First Item").unwrap();
        reg.register("item-2", "Second Item").unwrap();
        // Act / Assert
        assert_eq!(reg.list().len(), 2);
    }

    #[test]
    fn test_component_default_enabled() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("item", "Item").unwrap();
        // Act / Assert
        assert!(reg.get("item").unwrap().enabled);
    }

    #[test]
    fn test_initial_status_inactive() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register("item", "Item").unwrap();
        // Act / Assert
        assert_eq!(reg.get("item").unwrap().status, ComponentStatus::Inactive);
    }

    #[test]
    fn test_scan_features_detects_present_paths_aaa() {
        // Arrange — fixture root with two features present.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::fs::create_dir_all(root.join("etc/apt/sources.list.d")).unwrap();
        std::fs::write(root.join("usr/bin/sigmaos-mintupdate"), "").unwrap();
        std::fs::write(root.join("etc/apt/sources.list.d/debian.sources"), "").unwrap();

        // Act
        let features = scan_features(root);
        let report = parity_report(root);

        // Assert
        assert_eq!(features.len(), MINT_FEATURES.len());
        let update = features.iter().find(|f| f.id == "update-policy").unwrap();
        assert!(update.detected);
        assert_eq!(update.found, vec!["usr/bin/sigmaos-mintupdate"]);
        let sources = features
            .iter()
            .find(|f| f.id == "software-sources")
            .unwrap();
        assert!(sources.detected);
        assert_eq!(report.detected, 2);
        assert_eq!(report.missing, MINT_FEATURES.len() - 2);
    }

    #[test]
    fn test_scan_features_empty_root_reports_all_missing_aaa() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();

        // Act
        let report = parity_report(dir.path());

        // Assert
        assert_eq!(report.detected, 0);
        assert_eq!(report.missing, MINT_FEATURES.len());
        assert!(report.features.iter().all(|f| !f.detected));
    }
}

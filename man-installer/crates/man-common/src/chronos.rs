//! Chronos: backups of the whole computer (system, apps, settings and every
//! account's files) to a "MAN Chronos Disk", an external disk or a partition
//! made for it. Shared by the Chronos app, MAN Disks, MAN Setup, MAN Recovery
//! and the backend.
//!
//! A Chronos disk is one GPT partition of type [`CHRONOS_PARTTYPE`], named
//! [`CHRONOS_NAME`], holding a Btrfs filesystem labelled [`CHRONOS_NAME`]
//! (inside LUKS2 labelled [`CHRONOS_LUKS_LABEL`] when it has a password):
//!
//! ```text
//! /chronos.json                         ChronosDiskInfo
//! /Backups/<machine-id>/<id>/info.json  ChronosBackup
//! /Backups/<machine-id>/<id>/system     read-only copy of @system
//! /Backups/<machine-id>/<id>/home       read-only copy of @home
//! /Backups/<machine-id>/<id>/boot/      kernels when /boot is a partition
//! ```
//!
//! Everything on it belongs to root and only the backend writes to it, so
//! people can look at their files in Files but cannot put anything there.

use serde::{Deserialize, Serialize};

/// GPT partition type of Chronos partitions ("MANCHRONOS" in hex, more or less).
pub const CHRONOS_PARTTYPE: &str = "4d414e43-4852-4f4e-8f53-424b55503031";
/// Partition name and filesystem label.
pub const CHRONOS_NAME: &str = "MAN Chronos Disk";
pub const CHRONOS_LUKS_LABEL: &str = "MAN_CHRONOS";
/// Settings: written by the backend, readable by everyone.
pub const CHRONOS_CONFIG: &str = "/etc/man/chronos.json";
/// Keys that unlock password-protected Chronos disks for automatic backups
/// (root only, one `<luks-uuid>.key` per disk).
pub const CHRONOS_KEYS: &str = "/etc/man/chronos-keys";
/// What the backup service is doing, readable by everyone.
pub const CHRONOS_STATUS: &str = "/var/lib/man/chronos/status.json";
/// Where the backup service mounts the disk (root only).
pub const CHRONOS_MOUNT: &str = "/run/man-chronos/disk";
/// Read-only view for "Browse Backups" in Files.
pub const CHRONOS_BROWSE: &str = "/run/man-chronos/browse";
/// Smallest disk or partition offered for Chronos.
pub const CHRONOS_MIN: u64 = 16 << 30;
/// Systemd units started by the app and by the timer.
pub const CHRONOS_NOW_UNIT: &str = "man-chronos-backup.service";

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    #[default]
    Hourly,
    Daily,
    Weekly,
    /// Only when "Back Up Now" is pressed.
    Manual,
}

impl Frequency {
    pub const ALL: [Frequency; 4] = [Frequency::Hourly, Frequency::Daily, Frequency::Weekly, Frequency::Manual];

    /// Seconds between automatic backups (None for Manual).
    pub fn interval(self) -> Option<u64> {
        match self {
            Frequency::Hourly => Some(3600),
            Frequency::Daily => Some(86_400),
            Frequency::Weekly => Some(7 * 86_400),
            Frequency::Manual => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Frequency::Hourly => "Every Hour",
            Frequency::Daily => "Every Day",
            Frequency::Weekly => "Every Week",
            Frequency::Manual => "Only When I Ask",
        }
    }
}

/// The disk Chronos backs up to.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct ChronosDiskRef {
    /// UUID of the partition's content: the LUKS container when it has a
    /// password, the Btrfs filesystem otherwise.
    pub uuid: String,
    /// What people call it: the drive's model ("SanDisk Extreme").
    pub name: String,
    pub encrypted: bool,
    /// A partition on the computer's own disk (not safe if that disk breaks).
    pub internal: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct ChronosConfig {
    pub disk: Option<ChronosDiskRef>,
    pub frequency: Frequency,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ChronosState {
    #[default]
    Idle,
    Running,
}

/// Written by the backup service, shown by the Chronos app.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct ChronosStatus {
    pub state: ChronosState,
    /// What it is doing now ("Copying your files").
    #[serde(default)]
    pub phase: String,
    /// Bytes copied in the running backup, and the estimate (0 = unknown).
    #[serde(default)]
    pub done: u64,
    #[serde(default)]
    pub total: u64,
    /// RFC 3339, UTC.
    #[serde(default)]
    pub last_success: Option<String>,
    #[serde(default)]
    pub last_attempt: Option<String>,
    /// Why the last backup failed (cleared by a successful one).
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub oldest: Option<String>,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub disk_size: u64,
    #[serde(default)]
    pub disk_free: u64,
}

/// `/chronos.json` at the top of a Chronos disk.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct ChronosDiskInfo {
    pub format: u32,
    pub created: String,
}

/// One backup (`info.json`).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct ChronosBackup {
    /// `YYYYMMDD-HHMMSS`, UTC (like snapshot ids).
    pub id: String,
    pub created: String,
    pub machine_id: String,
    /// Computer name.
    pub hostname: String,
    pub version: String,
    /// amd64 or arm64: a backup only goes back onto the same kind of computer.
    pub arch: String,
    /// Accounts (user name, full name) in the backup.
    #[serde(default)]
    pub users: Vec<(String, String)>,
    /// The machine's disk was encrypted when it was backed up.
    #[serde(default)]
    pub encrypted_system: bool,
}

/// A Chronos disk found on this computer (for restoring).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct ChronosDiskFound {
    /// The partition.
    pub device: String,
    /// Drive name ("SanDisk Extreme") and size of the partition.
    pub name: String,
    pub size: u64,
    pub encrypted: bool,
    pub internal: bool,
    /// UUID as in [`ChronosDiskRef::uuid`].
    pub uuid: String,
}

/// Where a new Chronos disk is made.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChronosTarget {
    /// Erase this whole disk (`token` = [`crate::confirm_token`]).
    WholeDisk { disk: String, token: String },
    /// A new partition in unpartitioned space of a disk.
    FreeSpace { disk: String, token: String, start: u64, size: u64 },
    /// Take `size` bytes from the end of MAN's own partition.
    ShrinkSystem { size: u64 },
    /// A Chronos disk that already exists (after a reinstall, or a second computer).
    Existing { device: String },
}

/// Everything the Chronos app needs to choose a disk.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ChronosProbe {
    /// Disks that can be erased for Chronos (not the one MAN runs from).
    pub disks: Vec<crate::Disk>,
    /// MAN's own disk: free space on it can become a Chronos partition.
    pub system_disk: Option<crate::Disk>,
    /// Bytes that can be taken from MAN's partition (0 = not possible).
    pub shrinkable: u64,
    pub existing: Vec<ChronosDiskFound>,
}

pub fn valid_machine_id(s: &str) -> bool {
    s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Which backups to keep, like Time Machine: everything from the last day,
/// one per day for a month, one per week before that. `ids` are backup ids
/// (sortable timestamps); returns the ones to delete. The newest is always kept.
pub fn backups_to_prune(ids: &[String], now_id: &str) -> Vec<String> {
    let mut sorted: Vec<&String> = ids.iter().collect();
    sorted.sort();
    sorted.reverse();
    let parse = |id: &str| -> Option<i64> {
        // Days since 2000-01-01 (good enough for bucketing) and seconds in the day.
        let y: i64 = id.get(0..4)?.parse().ok()?;
        let m: i64 = id.get(4..6)?.parse().ok()?;
        let d: i64 = id.get(6..8)?.parse().ok()?;
        let hh: i64 = id.get(9..11)?.parse().ok()?;
        let mm: i64 = id.get(11..13)?.parse().ok()?;
        let ss: i64 = id.get(13..15)?.parse().ok()?;
        let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
        let era = y2.div_euclid(400);
        let yoe = y2 - era * 400;
        let doy = (153 * m2 + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
    };
    let Some(now) = parse(now_id) else { return vec![] };
    let mut keep_day = std::collections::HashSet::new();
    let mut keep_week = std::collections::HashSet::new();
    let mut out = vec![];
    for (i, id) in sorted.iter().enumerate() {
        let Some(t) = parse(id) else { continue };
        if i == 0 {
            keep_day.insert(t.div_euclid(86_400));
            keep_week.insert(t.div_euclid(7 * 86_400));
            continue;
        }
        let age = now - t;
        if age < 86_400 {
            continue;
        }
        if age < 30 * 86_400 {
            if !keep_day.insert(t.div_euclid(86_400)) {
                out.push(id.to_string());
            }
            continue;
        }
        if !keep_week.insert(t.div_euclid(7 * 86_400)) {
            out.push(id.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_like_time_machine() {
        let ids: Vec<String> = [
            "20261122-100000", "20261122-090000", "20261121-120000", // within a day: all kept
            "20261120-230000", "20261120-100000",                    // same day: newest kept
            "20261001-100000", "20261001-090000", "20260930-100000", // older than 30 days: one per week
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let gone = backups_to_prune(&ids, "20261122-110000");
        assert!(gone.contains(&"20261120-100000".to_string()));
        assert!(gone.contains(&"20261001-090000".to_string()));
        assert!(!gone.contains(&"20261121-120000".to_string()));
        assert!(!gone.contains(&"20261122-100000".to_string()));
        assert!(!gone.contains(&"20261120-230000".to_string()));
        // The newest is never pruned, however old.
        assert!(backups_to_prune(&["20200101-000000".into()], "20261122-110000").is_empty());
    }
}

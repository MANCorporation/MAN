//! Chronos backups (the disk layout is described in `man_common::chronos`).
//!
//! A backup is a pair of read-only snapshots of `@system` and `@home`, sent
//! with `btrfs send | btrfs receive` to the Chronos disk. The last pair sent
//! stays on MAN's own disk (`@chronos/<id>/`), so the next backup sends only
//! what changed since. Backups run in `man-chronos-backup.service` (started
//! by the app, the hourly timer and when the disk is plugged in), never in
//! the app itself, so closing the app does not stop them.
use crate::util::*;
use crate::{diskops, probe, recovery, snapshots, update};
use anyhow::{anyhow, bail, Result};
use man_common::*;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The top level of MAN's own Btrfs filesystem.
const SYS_TOP: &str = "/run/man-chronos/top";
/// On MAN's own disk: the last backup sent (`<id>/system`, `<id>/home`).
const LOCAL: &str = "@chronos";
const LOCK: &str = "/run/man-chronos/lock";
const BTRFS_OPTS: &str = "compress=zstd:1,noatime";
/// Kept free on the Chronos disk before a backup starts.
const KEEP_FREE_PERCENT: u64 = 10;
const MIB: u64 = 1 << 20;
/// Set while a restore runs: copies then report progress to the app.
static RESTORING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const GIB: u64 = 1 << 30;

// ─────────────────────────── Settings and status ───────────────────────────

pub fn config() -> ChronosConfig {
    read_to_string(CHRONOS_CONFIG).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_config(c: &ChronosConfig) -> Result<()> {
    write_file(CHRONOS_CONFIG, &(serde_json::to_string_pretty(c)? + "\n"), 0o644)
}

fn status() -> ChronosStatus {
    read_to_string(CHRONOS_STATUS).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_status(s: &ChronosStatus) {
    // Written next to it and renamed, so the app never reads half a file.
    let tmp = format!("{CHRONOS_STATUS}.new");
    if write_file(&tmp, &(serde_json::to_string(s).unwrap_or_default() + "\n"), 0o644).is_ok() {
        let _ = std::fs::rename(&tmp, CHRONOS_STATUS);
    }
}

fn update_status(f: impl FnOnce(&mut ChronosStatus)) {
    let mut s = status();
    f(&mut s);
    save_status(&s);
}

fn phase(text: &str) {
    info(text.to_string());
    update_status(|s| {
        s.phase = text.into();
    });
}

fn machine_id() -> Result<String> {
    let id = read_to_string("/etc/machine-id").unwrap_or_default().trim().to_string();
    if !valid_machine_id(&id) {
        bail!("This computer has no machine id.");
    }
    Ok(id)
}

fn key_path(uuid: &str) -> PathBuf {
    Path::new(CHRONOS_KEYS).join(format!("{uuid}.key"))
}

/// One running backup or restore at a time (the lock dies with the process).
struct Lock;

impl Lock {
    fn take() -> Result<Lock> {
        std::fs::create_dir_all("/run/man-chronos")?;
        if let Some(pid) = read_to_string(LOCK).and_then(|t| t.trim().parse::<u32>().ok()) {
            if Path::new(&format!("/proc/{pid}")).exists() && pid != std::process::id() {
                bail!("Chronos is already busy with a backup.");
            }
        }
        std::fs::write(LOCK, format!("{}\n", std::process::id()))?;
        Ok(Lock)
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(LOCK);
    }
}

// ─────────────────────────── Finding and opening disks ───────────────────────────

fn blkid(device: &str, tag: &str) -> Option<String> {
    query("blkid", &["-p", "-o", "value", "-s", tag, device]).filter(|s| !s.is_empty())
}

fn part_type(device: &str) -> Option<String> {
    query("lsblk", &["-ndo", "PARTTYPE", device]).map(|s| s.to_lowercase())
}

/// The drive a partition belongs to, as people know it.
fn drive_name(device: &str) -> String {
    let disk = query("lsblk", &["-ndo", "PKNAME", device]).unwrap_or_default();
    let model = query("lsblk", &["-ndo", "MODEL", &format!("/dev/{disk}")]).unwrap_or_default();
    if !model.is_empty() {
        model
    } else if is_internal(device) {
        "This Computer’s Disk".into()
    } else {
        "Backup Disk".into()
    }
}

fn is_internal(device: &str) -> bool {
    let disk = query("lsblk", &["-ndo", "PKNAME", device]).unwrap_or_default();
    let info = query("lsblk", &["-ndo", "TRAN,RM", &format!("/dev/{disk}")]).unwrap_or_default();
    !(info.split_whitespace().any(|w| w == "usb" || w == "1"))
}

/// Chronos partitions on this computer.
pub fn find_disks() -> Vec<ChronosDiskFound> {
    let out = query("lsblk", &["-lnpo", "PATH,TYPE,PARTTYPE,SIZE", "-b"]).unwrap_or_default();
    out.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (f.len() == 4 && f[1] == "part" && f[2].eq_ignore_ascii_case(CHRONOS_PARTTYPE)).then(|| (f[0].to_string(), f[3].parse().unwrap_or(0)))
        })
        .map(|(device, size): (String, u64)| {
            let fstype = blkid(&device, "TYPE").unwrap_or_default();
            ChronosDiskFound {
                name: drive_name(&device),
                size,
                encrypted: fstype == "crypto_LUKS",
                internal: is_internal(&device),
                uuid: blkid(&device, "UUID").unwrap_or_default(),
                device,
            }
        })
        .collect()
}

fn find_device(uuid: &str) -> Option<String> {
    find_disks().into_iter().find(|d| d.uuid == uuid).map(|d| d.device)
}

/// An unlocked LUKS container (by udisks, when someone opened it in Files).
fn unlocked_holder(device: &str) -> Option<String> {
    let name = device.rsplit('/').next()?;
    let holder = std::fs::read_dir(format!("/sys/class/block/{name}/holders")).ok()?.filter_map(|e| e.ok()).next()?;
    Some(format!("/dev/{}", holder.file_name().to_string_lossy()))
}

/// Unlock (when needed) and mount a Chronos disk at `at`. With neither
/// password nor key, the key stored for automatic backups is used.
fn open_disk(m: &mut Mounts, device: &str, password: Option<&str>, at: &Path, read_only: bool) -> Result<()> {
    let mut fs_dev = device.to_string();
    if blkid(device, "TYPE").as_deref() == Some("crypto_LUKS") {
        fs_dev = match unlocked_holder(device) {
            Some(h) => h,
            None => {
                let uuid = blkid(device, "UUID").unwrap_or_default();
                let secret = match password {
                    Some(p) => p.to_string(),
                    None => read_to_string(key_path(&uuid)).ok_or_else(|| anyhow!("The password of the backup disk is needed."))?,
                };
                let name = format!("man-chronos-{}", uuid.split('-').next().unwrap_or("disk"));
                m.luks_open(device, &name, &secret, read_only).map_err(|_| anyhow!("The password of the backup disk is not correct."))?
            }
        };
    }
    let opts = if read_only { "ro,subvolid=5".to_string() } else { format!("subvolid=5,{BTRFS_OPTS}") };
    m.mount(&fs_dev, at, &["-t", "btrfs", "-o", &opts]).map_err(|_| anyhow!("The backup disk could not be opened."))?;
    if !at.join("chronos.json").exists() {
        bail!("This is not a Chronos backup disk.");
    }
    Ok(())
}

/// Size and free bytes of a mounted Btrfs filesystem.
fn fs_space(path: &Path) -> (u64, u64) {
    let out = query("btrfs", &["filesystem", "usage", "-b", path.to_str().unwrap_or("/")]).unwrap_or_default();
    let field = |name: &str| {
        out.lines()
            .find_map(|l| l.trim().strip_prefix(name).map(|v| v.trim().split_whitespace().next().unwrap_or("0").parse::<u64>().unwrap_or(0)))
            .unwrap_or(0)
    };
    (field("Device size:"), field("Free (estimated):"))
}

// ─────────────────────────── Probing ───────────────────────────

pub fn probe() -> Result<ChronosProbe> {
    let disks = probe::disks()?;
    let live = disks.iter().find(|d| d.is_live).cloned();
    let existing = find_disks();
    let candidates = disks
        .into_iter()
        .filter(|d| !d.is_live && !d.read_only && d.size >= CHRONOS_MIN)
        // A disk that already is a Chronos disk is offered as "existing".
        .filter(|d| !d.partitions.iter().any(|p| p.parttype.as_deref() == Some(CHRONOS_PARTTYPE)))
        .collect();
    Ok(ChronosProbe { disks: candidates, system_disk: live, shrinkable: shrinkable().unwrap_or(0), existing })
}

/// MAN's own partition: (device with Btrfs, partition, LUKS mapper name if encrypted).
fn system_partition() -> Result<(String, String, Option<String>)> {
    let src = query("findmnt", &["-n", "-o", "SOURCE", "--mountpoint", "/"]).ok_or_else(|| anyhow!("MAN's disk was not found."))?;
    let dev = src.split('[').next().unwrap_or("").to_string();
    if dev.starts_with("/dev/mapper/") || dev.starts_with("/dev/dm-") {
        let name = query("lsblk", &["-ndo", "NAME", &dev]).unwrap_or_default();
        let st = run("cryptsetup", &["status", &name])?;
        let part = st.lines().find_map(|l| l.trim().strip_prefix("device:").map(|v| v.trim().to_string())).ok_or_else(|| anyhow!("The encrypted partition was not found."))?;
        Ok((dev, part, Some(name)))
    } else {
        Ok((dev.clone(), dev, None))
    }
}

fn sysfs_u64(part: &str, what: &str) -> Result<u64> {
    let name = part.rsplit('/').next().unwrap_or("");
    read_to_string(format!("/sys/class/block/{name}/{what}")).and_then(|s| s.trim().parse().ok()).ok_or_else(|| anyhow!("cannot read {what} of {part}"))
}

/// Bytes that can be taken from MAN's partition for a Chronos partition.
fn shrinkable() -> Result<u64> {
    if probe::is_apple_silicon() || snapshots::system_device().is_err() {
        return Ok(0); // the Mac's disk is macOS's; partitions there are made by DUHACH!
    }
    let (dev, _, _) = system_partition()?;
    let _ = dev;
    let (size, free) = fs_space(Path::new("/"));
    // Leave MAN at least 25 % free of what it keeps, and never less than 20 GB.
    let used = size.saturating_sub(free);
    let keep = (used + used / 4).max(20 * GIB).max(size / 4);
    let can = size.saturating_sub(keep) / GIB * GIB;
    Ok(if can >= CHRONOS_MIN { can } else { 0 })
}

// ─────────────────────────── Making a Chronos disk ───────────────────────────

fn settle() {
    let _ = run("udevadm", &["settle", "--timeout=15"]);
}

/// Unmount (and lock) everything on a disk that is about to be erased.
fn release_disk(disk: &Disk) -> Result<()> {
    for p in &disk.partitions {
        for mp in &p.mountpoints {
            if mp == "[SWAP]" {
                bail!("A part of this disk is in use by the system. Choose another disk.");
            }
            run("umount", &[mp]).map_err(|_| anyhow!("A part of this disk is in use. Close the files and apps using it, then try again."))?;
        }
        if let Some(h) = unlocked_holder(&p.path) {
            let name = query("lsblk", &["-ndo", "NAME", &h]).unwrap_or_default();
            let _ = run("cryptsetup", &["close", &name]);
        }
    }
    Ok(())
}

fn checked_disk(path: &str, token: &str) -> Result<Disk> {
    let disk = probe::disks()?.into_iter().find(|d| d.path == path).ok_or_else(|| anyhow!("The disk is no longer there."))?;
    if confirm_token(&disk) != token {
        bail!("The disk changed since you chose it. Nothing was changed; please choose it again.");
    }
    if disk.read_only {
        bail!("This disk cannot be written to.");
    }
    Ok(disk)
}

/// The partition of `disk` starting at byte `start`.
fn partition_at(disk: &str, start: u64) -> Result<String> {
    settle();
    let out = run("lsblk", &["-lnpo", "PATH,TYPE", disk])?;
    for l in out.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.get(1) == Some(&"part") && sysfs_u64(f[0], "start").ok().map(|s| s * 512) == Some(start) {
            return Ok(f[0].to_string());
        }
    }
    bail!("The new partition is ready after a restart. Restart the computer, then choose it again in Chronos.")
}

/// Erase a whole disk: one Chronos partition.
fn make_whole_disk(path: &str, token: &str) -> Result<String> {
    let disk = checked_disk(path, token)?;
    if disk.is_live {
        bail!("MAN runs from this disk; it cannot be erased.");
    }
    release_disk(&disk)?;
    run("wipefs", &["-a", path])?;
    run("sgdisk", &["--zap-all", path])?;
    let start = MIB;
    let size = (disk.size - start - MIB) / MIB * MIB;
    diskops::new_partition(path, start, size, CHRONOS_PARTTYPE, CHRONOS_NAME)?;
    run("partprobe", &[path]).ok();
    partition_at(path, start)
}

/// A new partition in free space; also works on the disk MAN runs from.
fn make_in_free_space(path: &str, token: &str, start: u64, size: u64) -> Result<String> {
    let disk = checked_disk(path, token)?;
    let (start, size) = (start.div_ceil(MIB) * MIB, size / MIB * MIB);
    if !disk.free.iter().any(|f| start >= f.start && start + size <= f.start + f.size) {
        bail!("This space on the disk is no longer free.");
    }
    if size < CHRONOS_MIN {
        bail!("The space is too small for backups.");
    }
    add_partition(path, start, size)
}

fn add_partition(path: &str, start: u64, size: u64) -> Result<String> {
    diskops::new_partition(path, start, size, CHRONOS_PARTTYPE, CHRONOS_NAME)?;
    partition_at(path, start)
}

/// Take `size` bytes from the end of MAN's own partition: Btrfs shrinks
/// first, then the partition, then the new partition goes into the gap.
fn make_from_system(size: u64) -> Result<String> {
    let size = size / GIB * GIB;
    if size < CHRONOS_MIN || size > shrinkable()? {
        bail!("There is not enough free space on this computer's disk for a backup partition of this size.");
    }
    let (_, part, mapper) = system_partition()?;
    let disk = format!("/dev/{}", query("lsblk", &["-ndo", "PKNAME", &part]).ok_or_else(|| anyhow!("MAN's disk was not found."))?);
    let num = sysfs_u64(&part, "partition")?;
    let start = sysfs_u64(&part, "start")? * 512;
    let part_size = sysfs_u64(&part, "size")? * 512;
    let new_part = (part_size - size) / MIB * MIB;
    // Data of an encrypted partition starts after the LUKS header.
    let offset = match &mapper {
        Some(name) => {
            let st = run("cryptsetup", &["status", name])?;
            st.lines().find_map(|l| l.trim().strip_prefix("offset:").and_then(|v| v.split_whitespace().next()).and_then(|v| v.parse::<u64>().ok())).unwrap_or(32768) * 512
        }
        None => 0,
    };
    let new_fs = new_part - offset - 16 * MIB;
    let devid = run("btrfs", &["filesystem", "show", "/"])?
        .lines()
        .find_map(|l| l.trim().strip_prefix("devid").and_then(|v| v.split_whitespace().next().map(String::from)))
        .unwrap_or_else(|| "1".into());
    info(format!("Shrinking MAN's partition from {} to {}", human_size(part_size), human_size(new_part)));
    run("btrfs", &["filesystem", "resize", &format!("{devid}:{new_fs}"), "/"])?;
    // The LUKS mapping keeps its old length until the next start; Btrfs no
    // longer uses that part, and nothing else writes through the mapping.
    diskops::shrink_partition(&disk, num as u32, new_part)?;
    if run("partx", &["-u", "--nr", &num.to_string(), &disk]).is_err() {
        info("The kernel keeps the old partition size until the next start.");
    }
    add_partition(&disk, start + new_part, part_size - new_part)
}

/// Format a partition as a Chronos disk. Returns the UUID people's config uses.
fn format_chronos(part: &str, password: Option<&str>) -> Result<String> {
    run("wipefs", &["-a", part])?;
    let mut m = Mounts::default();
    let (fs_dev, uuid) = match password {
        Some(pw) => {
            if pw.is_empty() {
                bail!("The password is empty.");
            }
            run_input("cryptsetup", &["luksFormat", "--type", "luks2", "--batch-mode", "--label", CHRONOS_LUKS_LABEL, "--key-file=-", part], Some(pw.as_bytes()))?;
            let uuid = blkid(part, "UUID").ok_or_else(|| anyhow!("The new backup disk has no id."))?;
            // A second key, kept on this computer, so backups run without asking.
            let key = random_key()?;
            let kp = key_path(&uuid);
            write_file(&kp, &key, 0o600)?;
            restrict_keys_dir();
            run_input("cryptsetup", &["luksAddKey", "--batch-mode", "--key-file=-", part, kp.to_str().unwrap()], Some(pw.as_bytes()))?;
            let dev = m.luks_open(part, "man-chronos-new", pw, false)?;
            (dev, uuid)
        }
        None => (part.to_string(), String::new()),
    };
    run("mkfs.btrfs", &["-f", "-L", CHRONOS_NAME, &fs_dev])?;
    let uuid = if uuid.is_empty() { blkid(&fs_dev, "UUID").ok_or_else(|| anyhow!("The new backup disk has no id."))? } else { uuid };
    let at = PathBuf::from("/run/man-chronos/format");
    m.mount(&fs_dev, &at, &["-o", BTRFS_OPTS])?;
    let info = ChronosDiskInfo { format: 1, created: rfc3339(now()) };
    write_file(at.join("chronos.json"), &(serde_json::to_string(&info)? + "\n"), 0o644)?;
    std::fs::create_dir_all(at.join("Backups"))?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755))?;
    std::fs::set_permissions(at.join("Backups"), std::fs::Permissions::from_mode(0o755))?;
    m.release();
    settle();
    Ok(uuid)
}

fn restrict_keys_dir() {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(CHRONOS_KEYS, std::fs::Permissions::from_mode(0o700));
}

fn random_key() -> Result<String> {
    let mut b = [0u8; 48];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Use an existing Chronos disk (or finish a Chronos partition that was never formatted).
fn adopt(device: &str, password: Option<&str>) -> Result<(String, bool)> {
    if part_type(device).as_deref() != Some(CHRONOS_PARTTYPE) {
        bail!("This is not a Chronos backup disk.");
    }
    match blkid(device, "TYPE").as_deref() {
        None => Ok((format_chronos(device, password)?, password.is_some())),
        Some("crypto_LUKS") => {
            let pw = password.ok_or_else(|| anyhow!("The password of the backup disk is needed."))?;
            let mut m = Mounts::default();
            open_disk(&mut m, device, Some(pw), Path::new("/run/man-chronos/check"), true)?;
            m.release();
            let uuid = blkid(device, "UUID").unwrap_or_default();
            let kp = key_path(&uuid);
            if !kp.exists() {
                let key = random_key()?;
                write_file(&kp, &key, 0o600)?;
                restrict_keys_dir();
                run_input("cryptsetup", &["luksAddKey", "--batch-mode", "--key-file=-", device, kp.to_str().unwrap()], Some(pw.as_bytes()))?;
            }
            Ok((uuid, true))
        }
        Some(_) => {
            let mut m = Mounts::default();
            open_disk(&mut m, device, None, Path::new("/run/man-chronos/check"), true)?;
            m.release();
            Ok((blkid(device, "UUID").unwrap_or_default(), false))
        }
    }
}

pub fn setup(target: &ChronosTarget, password: Option<&str>, frequency: Frequency) -> Result<String> {
    snapshots::system_device()?;
    let password = password.filter(|p| !p.is_empty());
    let (uuid, encrypted, device) = match target {
        ChronosTarget::Existing { device } => {
            let (uuid, enc) = adopt(device, password)?;
            (uuid, enc, device.clone())
        }
        _ => {
            let part = match target {
                ChronosTarget::WholeDisk { disk, token } => make_whole_disk(disk, token)?,
                ChronosTarget::FreeSpace { disk, token, start, size } => make_in_free_space(disk, token, *start, *size)?,
                ChronosTarget::ShrinkSystem { size } => make_from_system(*size)?,
                ChronosTarget::Existing { .. } => unreachable!(),
            };
            (format_chronos(&part, password)?, password.is_some(), part)
        }
    };
    let cfg = ChronosConfig { disk: Some(ChronosDiskRef { uuid, name: drive_name(&device), encrypted, internal: is_internal(&device) }), frequency };
    save_config(&cfg)?;
    update_status(|s| {
        s.last_error = None;
        s.state = ChronosState::Idle;
    });
    let _ = run("systemctl", &["enable", "--now", "man-chronos.timer"]);
    // The first backup starts right away (when the setup account is gone,
    // after MAN Setup, it starts at the next start).
    if !Path::new(OOBE_PENDING).exists() {
        let _ = run("systemctl", &["start", "--no-block", CHRONOS_NOW_UNIT]);
    }
    Ok("Chronos is ready. Your first backup starts now.".into())
}

pub fn set_frequency(frequency: Frequency) -> Result<String> {
    let mut c = config();
    c.frequency = frequency;
    save_config(&c)?;
    Ok("Saved.".into())
}

pub fn stop() -> Result<String> {
    let mut c = config();
    if let Some(d) = c.disk.take() {
        let _ = std::fs::remove_file(key_path(&d.uuid));
    }
    save_config(&c)?;
    let _ = run("systemctl", &["disable", "--now", "man-chronos.timer"]);
    save_status(&ChronosStatus::default());
    // The last backup kept on MAN's disk is not needed any more.
    if let Ok(dev) = snapshots::system_device() {
        let mut m = Mounts::default();
        if m.mount(&dev, Path::new(SYS_TOP), &["-o", "subvolid=5"]).is_ok() {
            remove_local(Path::new(SYS_TOP), None);
        }
    }
    Ok("Chronos is off. Your backups stay on the disk.".into())
}

// ─────────────────────────── Backing up ───────────────────────────

fn subvol_delete(p: &Path) {
    if p.exists() {
        if let Err(e) = run("btrfs", &["subvolume", "delete", p.to_str().unwrap()]) {
            info(format!("Warning: {e:#}"));
        }
    }
}

/// Delete a backup folder (its subvolumes, then the folder).
fn delete_backup(dir: &Path) {
    for s in ["system", "home"] {
        subvol_delete(&dir.join(s));
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Local copies of earlier backups on MAN's disk, except `keep`.
fn remove_local(top: &Path, keep: Option<&str>) {
    let base = top.join(LOCAL);
    let Ok(entries) = std::fs::read_dir(&base) else { return };
    for e in entries.flatten() {
        if Some(e.file_name().to_string_lossy().as_ref()) != keep {
            delete_backup(&e.path());
        }
    }
}

/// `btrfs send [-p parent] src | btrfs receive dir`, counting the bytes.
fn send_receive(src: &Path, parent: Option<&Path>, dir: &Path, done: &mut u64, total: u64) -> Result<()> {
    let mut args = vec!["send", "-q"];
    if let Some(p) = parent {
        args.extend(["-p", p.to_str().unwrap()]);
    }
    args.push(src.to_str().unwrap());
    log(&format!("$ btrfs {} | btrfs receive {}", args.join(" "), dir.display()));
    let mut send = Command::new("btrfs").args(&args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let mut recv = Command::new("btrfs")
        .args(["receive", "-q", dir.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut from = send.stdout.take().unwrap();
    let mut to = recv.stdin.take().unwrap();
    let mut buf = vec![0u8; 4 << 20];
    let mut last = std::time::Instant::now();
    let mut write_err = None;
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = to.write_all(&buf[..n]) {
            write_err = Some(e);
            break;
        }
        *done += n as u64;
        if last.elapsed().as_secs() >= 2 {
            last = std::time::Instant::now();
            let d = *done;
            if RESTORING.load(std::sync::atomic::Ordering::Relaxed) {
                if total > 0 {
                    emit(&Event::Progress { fraction: 0.05 + 0.75 * (d as f64 / total as f64).min(1.0), detail: format!("{} / {}", human_size(d), human_size(total)) });
                }
            }
            update_status(|s| {
                s.done = d;
                s.total = total;
            });
        }
    }
    drop(to);
    if write_err.is_some() {
        // Receive stopped early: stop send too, or it waits for us forever.
        let _ = send.kill();
    }
    drop(from);
    let so = send.wait_with_output()?;
    let ro = recv.wait_with_output()?;
    let err = |o: &std::process::Output| String::from_utf8_lossy(&o.stderr).trim().to_string();
    if !ro.status.success() {
        let e = err(&ro);
        log(&format!("  receive: {e}"));
        if e.contains("No space left") {
            bail!("NOSPACE");
        }
        bail!("Receiving the backup failed: {e}");
    }
    if !so.status.success() || write_err.is_some() {
        bail!("Reading the backup failed: {}", err(&so));
    }
    Ok(())
}

/// Bytes in the files below these folders (not crossing into other filesystems).
fn apparent_size(paths: &[&str]) -> u64 {
    paths
        .iter()
        .filter_map(|p| query("du", &["-sxb", "--apparent-size", p]))
        .filter_map(|o| o.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()))
        .sum()
}

/// Backups of one machine on the disk, oldest first.
fn machine_backups(dir: &Path) -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| valid_snapshot_id(n) && dir.join(n).join("info.json").exists())
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    ids
}

/// Kernels and boot images when /boot is a partition of its own (otherwise
/// they are part of the system copy). Files unchanged since the previous
/// backup share its disk space.
fn copy_boot(dest: &Path, previous: Option<&Path>) -> Result<()> {
    if !update::separate_boot() {
        return Ok(());
    }
    std::fs::create_dir_all(dest)?;
    for e in std::fs::read_dir("/boot")?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let meta = e.metadata()?;
        if !meta.is_file() || !["vmlinuz-", "initrd.img-", "config-", "System.map-"].iter().any(|p| name.starts_with(p)) {
            continue;
        }
        let same = previous.map(|p| p.join(&name)).filter(|p| {
            std::fs::metadata(p).is_ok_and(|m| m.len() == meta.len() && m.modified().ok() == meta.modified().ok())
        });
        let from = same.unwrap_or_else(|| e.path());
        run("cp", &["--reflink=auto", "--preserve=mode,timestamps", from.to_str().unwrap(), dest.join(&name).to_str().unwrap()])?;
    }
    Ok(())
}

fn users_of(sys: &Path) -> Vec<(String, String)> {
    read_to_string(sys.join("etc/passwd"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split(':').collect();
            let uid: u32 = f.get(2)?.parse().ok()?;
            ((1000..60000).contains(&uid) && f.len() >= 7 && !RESERVED_USERS.contains(&f[0]))
                .then(|| (f[0].to_string(), f[4].split(',').next().filter(|s| !s.is_empty()).unwrap_or(f[0]).to_string()))
        })
        .collect()
}

/// Free space on the disk: delete the oldest backups of this machine (never
/// the newest) until `KEEP_FREE_PERCENT` is free. False when nothing is left to delete.
fn make_room(disk: &Path, mdir: &Path, needed: u64) -> bool {
    loop {
        let (size, free) = fs_space(disk);
        if free >= needed.max(size * KEEP_FREE_PERCENT / 100) {
            return true;
        }
        let ids = machine_backups(mdir);
        if ids.len() <= 1 {
            return false;
        }
        info(format!("Making room: deleting the backup of {}", ids[0]));
        delete_backup(&mdir.join(&ids[0]));
        let _ = run("btrfs", &["filesystem", "sync", disk.to_str().unwrap()]);
    }
}

fn refresh_summary(disk: &Path, mdir: &Path) {
    let ids = machine_backups(mdir);
    let (size, free) = fs_space(disk);
    let oldest = ids.first().and_then(|id| read_to_string(mdir.join(id).join("info.json"))).and_then(|t| serde_json::from_str::<ChronosBackup>(&t).ok()).map(|b| b.created);
    update_status(|s| {
        s.count = ids.len() as u32;
        s.oldest = oldest;
        s.disk_size = size;
        s.disk_free = free;
    });
}

/// `chronos-auto` (timer, disk plugged in): back up when one is due.
/// `chronos-backup` (Back Up Now): always.
pub fn backup(force: bool) -> Result<()> {
    let cfg = config();
    let Some(disk) = cfg.disk.clone() else { return Ok(()) };
    if Path::new(OOBE_PENDING).exists() || recovery::active() || snapshots::system_device().is_err() {
        return Ok(());
    }
    if !force {
        let Some(interval) = cfg.frequency.interval() else { return Ok(()) };
        let last = status().last_success.unwrap_or_default();
        // RFC 3339 strings compare like times.
        if !last.is_empty() && last > rfc3339(now().saturating_sub(interval - 300)) {
            return Ok(());
        }
    }
    let Some(device) = find_device(&disk.uuid) else {
        if force {
            update_status(|s| s.last_error = Some(format!("The backup disk “{}” is not connected.", disk.name)));
            bail!("The backup disk “{}” is not connected.", disk.name);
        }
        return Ok(()); // unplugged: the next plug-in or timer tries again
    };
    let _lock = Lock::take()?;
    update_status(|s| {
        s.state = ChronosState::Running;
        s.done = 0;
        s.total = 0;
        s.last_attempt = Some(rfc3339(now()));
    });
    let result = run_backup(&device);
    update_status(|s| {
        s.state = ChronosState::Idle;
        s.phase.clear();
        match &result {
            Ok(created) => {
                s.last_success = Some(created.clone());
                s.last_error = None;
            }
            Err(e) => s.last_error = Some(format!("{e}")),
        }
    });
    result.map(|_| ())
}

fn run_backup(device: &str) -> Result<String> {
    let dev = snapshots::system_device()?;
    let mid = machine_id()?;
    let mut m = Mounts::default();
    let top = PathBuf::from(SYS_TOP);
    m.mount(&dev, &top, &["-o", "subvolid=5"])?;
    let disk = PathBuf::from(CHRONOS_MOUNT);
    phase("Opening the backup disk");
    open_disk(&mut m, device, None, &disk, false)?;
    let mdir = disk.join("Backups").join(&mid);
    std::fs::create_dir_all(&mdir)?;

    let mut ts = now();
    let id = loop {
        let id = snapshot_id(ts);
        if !mdir.join(&id).exists() && !top.join(LOCAL).join(&id).exists() {
            break id;
        }
        ts += 1;
    };
    // The newest earlier backup present on both sides is the base.
    let on_disk = machine_backups(&mdir);
    let parent = on_disk.iter().rev().find(|p| top.join(LOCAL).join(p).join("system").exists() && top.join(LOCAL).join(p).join("home").exists()).cloned();

    phase("Taking a picture of this computer");
    let local = top.join(LOCAL).join(&id);
    std::fs::create_dir_all(&local)?;
    let snap = (|| -> Result<()> {
        run("btrfs", &["subvolume", "snapshot", "-r", "/", local.join("system").to_str().unwrap()])?;
        run("btrfs", &["subvolume", "snapshot", "-r", "/home", local.join("home").to_str().unwrap()])?;
        Ok(())
    })();
    if let Err(e) = snap {
        delete_backup(&local);
        return Err(e);
    }

    let incoming = mdir.join(format!(".incoming-{id}"));
    let result = (|| -> Result<()> {
        // For a first backup: the size of all files (MAN's disk is
        // compressed, the copy is sent uncompressed).
        let total = if parent.is_none() { apparent_size(&["/", "/home"]) } else { 0 };
        if !make_room(&disk, &mdir, total + total / 10) && parent.is_none() {
            let (_, free) = fs_space(&disk);
            if free < total {
                bail!("The backup disk is too small for this computer. It needs about {}.", human_size(total));
            }
        }
        let mut done = 0u64;
        let attempt = |parent: Option<&String>, done: &mut u64| -> Result<()> {
            if incoming.exists() {
                delete_backup(&incoming);
            }
            std::fs::create_dir_all(&incoming)?;
            phase("Copying the system and apps");
            send_receive(&local.join("system"), parent.map(|p| top.join(LOCAL).join(p).join("system")).as_deref(), &incoming, done, total)?;
            phase("Copying your files");
            send_receive(&local.join("home"), parent.map(|p| top.join(LOCAL).join(p).join("home")).as_deref(), &incoming, done, total)?;
            Ok(())
        };
        let mut tries = 0;
        loop {
            match attempt(parent.as_ref(), &mut done) {
                Ok(()) => break,
                Err(e) if e.to_string() == "NOSPACE" && tries < 30 => {
                    tries += 1;
                    let ids = machine_backups(&mdir);
                    // Keep the base of this backup.
                    let Some(victim) = ids.iter().find(|i| Some(*i) != parent.as_ref()).cloned() else {
                        bail!("The backup disk is full.");
                    };
                    info(format!("The disk is full: deleting the backup of {victim}"));
                    delete_backup(&mdir.join(&victim));
                    done = 0;
                }
                Err(e) if e.to_string() == "NOSPACE" => bail!("The backup disk is full."),
                Err(e) if parent.is_some() && tries == 0 => {
                    // The base may be unusable: send everything instead.
                    info(format!("Incremental backup failed ({e:#}); copying everything"));
                    done = 0;
                    attempt(None, &mut done)?;
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        phase("Saving start-up files");
        copy_boot(&incoming.join("boot"), parent.as_ref().map(|p| mdir.join(p).join("boot")).as_deref())?;
        let info = ChronosBackup {
            id: id.clone(),
            created: rfc3339(ts),
            machine_id: mid.clone(),
            hostname: read_to_string("/etc/hostname").unwrap_or_default().trim().to_string(),
            version: update::current_version(),
            arch: SYSTEM_ARCH.into(),
            users: users_of(Path::new("/")),
            encrypted_system: dev.starts_with("/dev/mapper/") || dev.starts_with("/dev/dm-"),
        };
        write_file(incoming.join("info.json"), &(serde_json::to_string_pretty(&info)? + "\n"), 0o644)?;
        std::fs::rename(&incoming, mdir.join(&id))?;
        Ok(())
    })();
    if let Err(e) = result {
        if incoming.exists() {
            delete_backup(&incoming);
        }
        delete_backup(&local);
        refresh_summary(&disk, &mdir);
        return Err(e);
    }

    phase("Cleaning up");
    // Only the newest pair stays on MAN's disk, as the base for the next one.
    remove_local(&top, Some(&id));
    let all = machine_backups(&mdir);
    for old in backups_to_prune(&all, &id) {
        info(format!("Removing the older backup {old}"));
        delete_backup(&mdir.join(&old));
    }
    refresh_summary(&disk, &mdir);
    info(format!("Backup {id} finished"));
    Ok(rfc3339(ts))
}

// ─────────────────────────── Looking at backups ───────────────────────────

fn read_backups(disk: &Path) -> Vec<ChronosBackup> {
    let mut v = vec![];
    for m in std::fs::read_dir(disk.join("Backups")).map(|r| r.flatten().collect::<Vec<_>>()).unwrap_or_default() {
        let mdir = m.path();
        for id in machine_backups(&mdir) {
            if let Some(b) = read_to_string(mdir.join(&id).join("info.json")).and_then(|t| serde_json::from_str::<ChronosBackup>(&t).ok()) {
                if mdir.join(&id).join("system").is_dir() && mdir.join(&id).join("home").is_dir() {
                    v.push(b);
                }
            }
        }
    }
    v.sort_by(|a, b| b.created.cmp(&a.created));
    v
}

pub fn list(device: &str, password: Option<&str>) -> Result<Vec<ChronosBackup>> {
    if part_type(device).as_deref() != Some(CHRONOS_PARTTYPE) {
        bail!("This is not a Chronos backup disk.");
    }
    let mut m = Mounts::default();
    let at = PathBuf::from("/run/man-chronos/list");
    open_disk(&mut m, device, password.filter(|p| !p.is_empty()), &at, true)?;
    Ok(read_backups(&at))
}

/// Show the backup disk read-only at CHRONOS_BROWSE, for Files. It is
/// unmounted again after two hours.
pub fn browse() -> Result<String> {
    let cfg = config();
    let disk = cfg.disk.ok_or_else(|| anyhow!("Chronos has no backup disk yet."))?;
    let device = find_device(&disk.uuid).ok_or_else(|| anyhow!("The backup disk “{}” is not connected.", disk.name))?;
    let at = Path::new(CHRONOS_BROWSE);
    if query("findmnt", &["-n", "--mountpoint", CHRONOS_BROWSE]).is_none() {
        let mut m = Mounts::default();
        open_disk(&mut m, &device, None, at, true)?;
        // Keep it mounted after this process ends.
        m.forget();
        let _ = run("systemd-run", &["--on-active=2h", "--unit=man-chronos-browse-end", "--collect", "umount", "-l", CHRONOS_BROWSE]);
    }
    let mid = machine_id()?;
    let dir = at.join("Backups").join(&mid);
    Ok(if dir.is_dir() { dir } else { at.join("Backups") }.to_string_lossy().into_owned())
}

// ─────────────────────────── Restoring ───────────────────────────

/// Machine files that belong to the disk MAN is on now, not to the backup.
const KEEP_FROM_CURRENT: &[&str] = &["etc/fstab", "etc/crypttab", recovery::SYSTEM_MARK];

fn fstab_source(fstab: &str, mountpoint: &str) -> Option<String> {
    fstab.lines().filter(|l| !l.trim_start().starts_with('#')).find_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.get(1) == Some(&mountpoint)).then(|| f[0].to_string())
    })
}

fn resolve(spec: &str) -> Option<String> {
    if let Some(u) = spec.strip_prefix("UUID=") {
        query("blkid", &["-U", u])
    } else if let Some(l) = spec.strip_prefix("LABEL=") {
        query("blkid", &["-L", l])
    } else {
        Some(spec.to_string())
    }
}

pub fn restore(device: &str, password: Option<&str>, machine: &str, id: &str, admin: Option<(String, String)>) -> Result<String> {
    if !valid_machine_id(machine) || !valid_snapshot_id(id) {
        bail!("Invalid backup.");
    }
    let _lock = Lock::take()?;
    RESTORING.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut m = Mounts::default();
    let in_recovery = recovery::active();
    let sys_dev = if in_recovery { recovery::device()? } else { snapshots::system_device()? };
    let top = PathBuf::from(SYS_TOP);
    m.mount(&sys_dev, &top, &["-o", "subvolid=5"])?;
    if in_recovery {
        let (user, pw) = admin.ok_or_else(|| anyhow!("An administrator's password is needed."))?;
        recovery::check_password(&top.join("@system"), &user, &pw)?;
    }
    progress(0.02, "Opening the backup disk");
    let disk = PathBuf::from("/run/man-chronos/restore-from");
    open_disk(&mut m, device, password.filter(|p| !p.is_empty()), &disk, true)?;
    let bdir = disk.join("Backups").join(machine).join(id);
    let backup: ChronosBackup = read_to_string(bdir.join("info.json")).and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| anyhow!("This backup was not found."))?;
    if backup.arch != SYSTEM_ARCH {
        bail!("This backup is from a different kind of computer and cannot be restored here.");
    }

    // Received copies land in @chronos/<id> (read-only); they stay as the
    // base of the next backup.
    let stamp = snapshot_id(now());
    let local = top.join(LOCAL).join(id);
    if local.exists() {
        delete_backup(&local);
    }
    std::fs::create_dir_all(&local)?;
    let new_sys = top.join(format!("@system.chronos-{stamp}"));
    let new_home = top.join(format!("@home.chronos-{stamp}"));
    let result = (|| -> Result<()> {
        progress(0.03, "Checking the space on this computer");
        let total = apparent_size(&[bdir.join("system").to_str().unwrap(), bdir.join("home").to_str().unwrap()]);
        let (_, free) = fs_space(&top);
        // MAN's disk is compressed: about 60 % of the files' size is needed.
        if free < total / 10 * 6 {
            bail!("There is not enough free space on this computer’s disk to restore this backup. It needs about {}.", human_size(total / 10 * 6));
        }
        let mut done = 0;
        progress(0.05, "Copying the system and apps");
        send_receive(&bdir.join("system"), None, &local, &mut done, total)?;
        progress(0.05 + 0.75 * (done as f64 / total.max(1) as f64).min(1.0), "Copying your files");
        send_receive(&bdir.join("home"), None, &local, &mut done, total)?;
        progress(0.8, "Preparing the restored system");
        run("btrfs", &["subvolume", "snapshot", local.join("system").to_str().unwrap(), new_sys.to_str().unwrap()])?;
        run("btrfs", &["subvolume", "snapshot", local.join("home").to_str().unwrap(), new_home.to_str().unwrap()])?;
        // This disk's own fstab, crypttab and Recovery: the backup may come from another disk.
        let cur = top.join("@system");
        for rel in KEEP_FROM_CURRENT {
            let src = cur.join(rel);
            let dst = new_sys.join(rel);
            if src.exists() {
                std::fs::create_dir_all(dst.parent().unwrap())?;
                std::fs::copy(&src, &dst)?;
            } else if rel.ends_with("crypttab") && dst.exists() {
                std::fs::write(&dst, "")?;
            }
        }
        let _ = std::fs::remove_file(new_sys.join(OOBE_PENDING.trim_start_matches('/')));
        // The status inside the copy is from the moment it was taken (a backup was running).
        let st = ChronosStatus { last_success: Some(backup.created.clone()), last_attempt: Some(backup.created.clone()), ..Default::default() };
        write_file(new_sys.join(CHRONOS_STATUS.trim_start_matches('/')), &(serde_json::to_string(&st)? + "\n"), 0o644)?;
        prepare_boot(&sys_dev, &new_sys, &bdir.join("boot"), &format!("@system.chronos-{stamp}"))?;
        Ok(())
    })();
    if let Err(e) = result {
        let e = if e.to_string() == "NOSPACE" { anyhow!("This computer’s disk became full while restoring. Nothing was changed.") } else { e };
        for p in [&new_sys, &new_home] {
            if p.exists() {
                let _ = snapshots::delete_subvolume_tree(&top, p.file_name().unwrap().to_str().unwrap());
            }
        }
        delete_backup(&local);
        return Err(e);
    }
    progress(0.95, "Switching to the restored system");
    remove_local(&top, Some(id));
    for (name, new) in [("@system", &new_sys), ("@home", &new_home)] {
        let cur = top.join(name);
        if cur.exists() {
            std::fs::rename(&cur, top.join(format!("{name}.old-{stamp}")))?;
        }
        std::fs::rename(new, &cur)?;
    }
    write_file(top.join("@system/var/lib/man/rollback-done"), &format!("chronos {id}\n"), 0o644)?;
    progress(1.0, "Done");
    let when = backup.created.replace('T', " ").trim_end_matches('Z').to_string();
    Ok(format!("This computer was restored from the backup of {when} (UTC). Restart to use it."))
}

fn progress(fraction: f64, detail: &str) {
    emit(&Event::Progress { fraction, detail: detail.into() });
    info(detail.to_string());
}

/// Kernels into the boot partition (when there is one), new boot images
/// (the disk's encryption may differ from the backup's) and the boot menu.
fn prepare_boot(sys_dev: &str, new: &Path, backup_boot: &Path, subvol: &str) -> Result<()> {
    let fstab = read_to_string(new.join("etc/fstab")).unwrap_or_default();
    let _ = new;
    let mut m = Mounts::default();
    let root = PathBuf::from("/run/man-chronos/new");
    m.mount(sys_dev, &root, &["-o", &format!("subvol={subvol}")])?;
    let boot_part = fstab_source(&fstab, "/boot").and_then(|s| resolve(&s));
    if let Some(bp) = &boot_part {
        m.mount(bp, &root.join("boot"), &[])?;
        if backup_boot.is_dir() {
            for e in std::fs::read_dir(backup_boot)?.flatten() {
                run("cp", &["--preserve=mode,timestamps", e.path().to_str().unwrap(), root.join("boot").join(e.file_name()).to_str().unwrap()])?;
            }
        }
    }
    if let Some(esp) = fstab_source(&fstab, "/boot/efi").and_then(|s| resolve(&s)) {
        let _ = m.mount(&esp, &root.join("boot/efi"), &[]);
    }
    m.mount("/dev", &root.join("dev"), &["--bind"])?;
    m.mount("proc", &root.join("proc"), &["-t", "proc"])?;
    m.mount("sysfs", &root.join("sys"), &["-t", "sysfs"])?;
    m.mount("tmpfs", &root.join("run"), &["-t", "tmpfs"])?;
    if Path::new("/run/udev").is_dir() {
        let _ = m.mount("/run/udev", &root.join("run/udev"), &["--bind"]);
    }
    let kernels: Vec<String> = std::fs::read_dir(root.join("usr/lib/modules"))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|v| root.join("boot").join(format!("vmlinuz-{v}")).exists())
        .collect();
    if kernels.is_empty() {
        bail!("The backup has no start-up files for its system.");
    }
    for v in &kernels {
        let mode = if root.join(format!("boot/initrd.img-{v}")).exists() { "-u" } else { "-c" };
        chroot(&root, &["update-initramfs", mode, "-k", v])?;
    }
    // GRUB sees the new system under its temporary name; after the switch it is @system.
    chroot(&root, &["grub-mkconfig", "-o", "/boot/grub/grub.cfg.chronos"])?;
    let cfg = root.join("boot/grub/grub.cfg.chronos");
    let text = std::fs::read_to_string(&cfg)?.replace(subvol, "@system");
    std::fs::write(root.join("boot/grub/grub.cfg"), text)?;
    let _ = std::fs::remove_file(&cfg);
    Ok(())
}

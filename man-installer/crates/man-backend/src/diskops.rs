//! MAN Disks: the changes that need administrator rights. Mounting and
//! ejecting go through udisks from the app itself.
//!
//! Never touched: the disk MAN runs from (except free space on it and
//! partitions that are not in use), anything mounted, and on Apple Silicon
//! Macs the internal disk (it belongs to macOS; DUHACH! manages MAN's part).
use crate::probe;
use crate::util::*;
use anyhow::{anyhow, bail, Result};
use man_common::*;

const MIB: u64 = 1 << 20;
const LINUX_DATA: &str = "0fc63daf-8483-4772-8e79-3d69d8477de4";
const BASIC_DATA: &str = "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7";

fn settle() {
    let _ = run("udevadm", &["settle", "--timeout=15"]);
}

fn mac_internal(disk: &Disk) -> bool {
    probe::is_apple_silicon() && !disk.removable && disk.transport != "usb"
}

fn find_disk(path: &str) -> Result<Disk> {
    probe::disks()?.into_iter().find(|d| d.path == path).ok_or_else(|| anyhow!("The disk is no longer there."))
}

fn checked(path: &str, token: &str) -> Result<Disk> {
    let d = find_disk(path)?;
    if confirm_token(&d) != token {
        bail!("The disk changed since you chose it. Nothing was changed; please choose it again.");
    }
    if d.read_only {
        bail!("This disk cannot be written to.");
    }
    if mac_internal(&d) {
        bail!("The Mac's own disk is managed by macOS. Use DUHACH! in macOS to change MAN's space.");
    }
    Ok(d)
}

fn partition(device: &str) -> Result<(Disk, Partition)> {
    for d in probe::disks()? {
        if let Some(p) = d.partitions.iter().find(|p| p.path == device) {
            if d.read_only {
                bail!("This disk cannot be written to.");
            }
            if mac_internal(&d) {
                bail!("The Mac's own disk is managed by macOS. Use DUHACH! in macOS to change MAN's space.");
            }
            return Ok((d.clone(), p.clone()));
        }
    }
    bail!("The partition is no longer there.")
}

/// Unmount (and lock again) what is mounted from a partition. Partitions
/// MAN itself uses (/, /home, /boot, swap …) are refused.
fn release(p: &Partition) -> Result<()> {
    for mp in &p.mountpoints {
        let system = ["/", "/home", "/boot", "/boot/efi", "/.snapshots", "[SWAP]", "/run/live/medium"].contains(&mp.as_str()) || mp.starts_with("/usr");
        if system {
            bail!("MAN is using this partition, so it cannot be changed.");
        }
        run("umount", &[mp]).map_err(|_| anyhow!("The partition is in use. Close the files and apps using it, then try again."))?;
    }
    let name = p.path.rsplit('/').next().unwrap_or("");
    if let Ok(h) = std::fs::read_dir(format!("/sys/class/block/{name}/holders")) {
        for e in h.flatten() {
            let dm = format!("/dev/{}", e.file_name().to_string_lossy());
            let _ = run("umount", &[&dm]);
            let mapper = query("lsblk", &["-ndo", "NAME", &dm]).unwrap_or_default();
            run("cryptsetup", &["close", &mapper]).map_err(|_| anyhow!("The partition is in use. Close the files and apps using it, then try again."))?;
        }
    }
    Ok(())
}

fn clean_name(name: &str, max: usize) -> String {
    let n: String = name.chars().filter(|c| !c.is_control() && *c != '"' && *c != '\\').take(max).collect();
    let n = n.trim().to_string();
    if n.is_empty() { "Untitled".into() } else { n }
}

/// Make a filesystem. Formats: exfat, fat32, ntfs, ext4, btrfs.
fn mkfs(device: &str, format: &str, name: &str) -> Result<()> {
    run("wipefs", &["-a", device])?;
    match format {
        "exfat" => run("mkfs.exfat", &["-L", &clean_name(name, 15), device]),
        "fat32" => run("mkfs.vfat", &["-F", "32", "-n", &clean_name(name, 11).to_uppercase(), device]),
        "ntfs" => run("mkfs.ntfs", &["-Q", "-F", "-L", &clean_name(name, 32), device]),
        "ext4" => run("mkfs.ext4", &["-F", "-L", &clean_name(name, 16), device]),
        "btrfs" => run("mkfs.btrfs", &["-f", "-L", &clean_name(name, 64), device]),
        _ => bail!("Unknown format {format}."),
    }
    .map_err(|e| anyhow!("Formatting failed: {e:#}"))?;
    // Files on ext4/btrfs belong to root right after formatting; give the
    // top folder to everyone like a USB stick (sticky, like /tmp).
    if format == "ext4" || format == "btrfs" {
        let mut m = Mounts::default();
        let at = std::path::PathBuf::from("/run/man-disks/new");
        if m.mount(device, &at, &[]).is_ok() {
            let _ = run("chmod", &["1777", at.to_str().unwrap()]);
        }
    }
    settle();
    Ok(())
}

fn type_for(format: &str) -> &'static str {
    match format {
        "ext4" | "btrfs" => LINUX_DATA,
        _ => BASIC_DATA,
    }
}

pub(crate) fn sector_size(disk: &str) -> u64 {
    query("blockdev", &["--getss", disk]).and_then(|s| s.parse().ok()).unwrap_or(512)
}

/// /dev/sda + 2 = /dev/sda2, /dev/nvme0n1 + 2 = /dev/nvme0n1p2.
pub(crate) fn part_path(disk: &str, n: u32) -> String {
    if disk.ends_with(|c: char| c.is_ascii_digit()) { format!("{disk}p{n}") } else { format!("{disk}{n}") }
}

/// Numbers used in the partition table (also partitions the kernel does not know yet).
fn used_numbers(disk: &str) -> Vec<u32> {
    let out = query("sgdisk", &["-p", disk]).unwrap_or_default();
    out.lines()
        .skip_while(|l| !l.trim_start().starts_with("Number"))
        .skip(1)
        .filter_map(|l| l.split_whitespace().next()?.parse().ok())
        .collect()
}

/// A new GPT partition over bytes [start, start + size). Returns its number;
/// the kernel is told about it even when the disk is in use.
pub(crate) fn new_partition(disk: &str, start: u64, size: u64, type_guid: &str, name: &str) -> Result<u32> {
    let ss = sector_size(disk);
    let used = used_numbers(disk);
    let n = (1..=128u32).find(|n| !used.contains(n)).ok_or_else(|| anyhow!("The partition table is full."))?;
    let (first, last) = (start / ss, (start + size) / ss - 1);
    run("sgdisk", &[&format!("-n{n}:{first}:{last}"), &format!("-t{n}:{type_guid}"), &format!("-c{n}:{name}"), disk])?;
    if run("partx", &["-a", "--nr", &n.to_string(), disk]).is_err() {
        let _ = run("partprobe", &[disk]);
    }
    settle();
    Ok(n)
}

/// Make partition `n` end earlier (same start, type, id and name).
pub(crate) fn shrink_partition(disk: &str, n: u32, new_size: u64) -> Result<()> {
    let ss = sector_size(disk);
    let info = run("sgdisk", &["-i", &n.to_string(), disk])?;
    let field = |k: &str| info.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string()).unwrap_or_default();
    let first: u64 = field("First sector:").split_whitespace().next().and_then(|v| v.parse().ok()).ok_or_else(|| anyhow!("The partition was not found."))?;
    let code = field("Partition GUID code:").split_whitespace().next().unwrap_or("").to_string();
    let guid = field("Partition unique GUID:");
    let name = field("Partition name:").trim_matches('\'').to_string();
    let last = first + new_size / ss - 1;
    let mut args = vec![format!("-d{n}"), format!("-n{n}:{first}:{last}"), format!("-t{n}:{code}"), format!("-u{n}:{guid}")];
    if !name.is_empty() {
        args.push(format!("-c{n}:{name}"));
    }
    args.push(disk.to_string());
    run("sgdisk", &args.iter().map(String::as_str).collect::<Vec<_>>())?;
    Ok(())
}

fn partition_starting(disk: &str, start: u64) -> Result<String> {
    settle();
    for l in run("lsblk", &["-lnpo", "PATH,TYPE", disk])?.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.get(1) == Some(&"part") {
            let name = f[0].rsplit('/').next().unwrap_or("");
            let s: Option<u64> = read_to_string(format!("/sys/class/block/{name}/start")).and_then(|s| s.trim().parse().ok());
            if s.map(|s| s * 512) == Some(start) {
                return Ok(f[0].to_string());
            }
        }
    }
    bail!("The new partition did not show up. Restart the computer and try again.")
}

pub fn erase(path: &str, token: &str, format: &str, name: &str) -> Result<String> {
    let d = checked(path, token)?;
    if d.is_live {
        bail!("MAN runs from this disk; it cannot be erased.");
    }
    for p in &d.partitions {
        release(p)?;
    }
    run("wipefs", &["-a", path])?;
    run("sgdisk", &["--zap-all", path])?;
    let size = (d.size - 2 * MIB) / MIB * MIB;
    let n = new_partition(path, MIB, size, type_for(format), &clean_name(name, 36))?;
    let _ = run("partprobe", &[path]);
    let part = partition_starting(path, MIB).unwrap_or_else(|_| part_path(path, n));
    mkfs(&part, format, name)?;
    Ok(format!("“{}” is erased.", d.model))
}

pub fn create(path: &str, token: &str, start: u64, size: u64, format: &str, name: &str) -> Result<String> {
    let d = checked(path, token)?;
    let (start, size) = (start.div_ceil(MIB) * MIB, size / MIB * MIB);
    if size < 16 * MIB || !d.free.iter().any(|f| start >= f.start && start + size <= f.start + f.size) {
        bail!("This space on the disk is no longer free.");
    }
    new_partition(path, start, size, type_for(format), &clean_name(name, 36))?;
    let part = partition_starting(path, start)?;
    mkfs(&part, format, name)?;
    Ok("The partition was created.".into())
}

pub fn format(device: &str, format: &str, name: &str) -> Result<String> {
    let (_, p) = partition(device)?;
    if p.parttype.as_deref() == Some(CHRONOS_PARTTYPE) {
        bail!("This is a MAN Chronos Disk. Turn off backups to it in Chronos first, or delete the partition.");
    }
    if p.label.as_deref() == Some(BTRFS_LABEL) || p.label.as_deref() == Some(LUKS_LABEL) || p.is_esp {
        bail!("This partition holds a MAN installation or start-up files. It is not erased from here.");
    }
    release(&p)?;
    mkfs(device, format, name)?;
    Ok("The partition was erased.".into())
}

pub fn delete(device: &str) -> Result<String> {
    let (d, p) = partition(device)?;
    if p.label.as_deref() == Some(BTRFS_LABEL) || p.label.as_deref() == Some(LUKS_LABEL) || p.is_esp {
        bail!("This partition holds a MAN installation or start-up files. It is not deleted from here.");
    }
    if p.parttype.as_deref() == Some(CHRONOS_PARTTYPE) {
        let cfg = crate::chronos::config();
        let uuid = query("blkid", &["-p", "-o", "value", "-s", "UUID", device]).unwrap_or_default();
        if cfg.disk.is_some_and(|c| c.uuid == uuid) {
            bail!("Chronos is backing up to this partition. Turn off backups in Chronos first.");
        }
    }
    release(&p)?;
    let name = device.rsplit('/').next().unwrap_or("");
    let num = read_to_string(format!("/sys/class/block/{name}/partition")).map(|s| s.trim().to_string()).ok_or_else(|| anyhow!("Partition number not found."))?;
    run("wipefs", &["-a", device])?;
    run("sgdisk", &[&format!("-d{num}"), &d.path])?;
    if run("partx", &["-d", "--nr", &num, &d.path]).is_err() {
        let _ = run("partprobe", &[&d.path]);
    }
    settle();
    Ok("The partition was deleted.".into())
}

/// First Aid: check and repair. Mounted Btrfs is checked while in use (scrub).
pub fn check(device: &str) -> Result<String> {
    let (_, p) = partition(device).or_else(|_| -> Result<(Disk, Partition)> { bail!("Choose a partition to check.") })?;
    let fs = p.fstype.clone().unwrap_or_default();
    if fs == "btrfs" && !p.mountpoints.is_empty() {
        let out = run("btrfs", &["scrub", "start", "-B", &p.mountpoints[0]])?;
        let errors = out.lines().find(|l| l.contains("Error summary")).unwrap_or("").to_string();
        return Ok(if errors.contains("no errors") || errors.is_empty() { "No problems were found.".into() } else { format!("Problems were found: {}", errors.trim()) });
    }
    if !p.mountpoints.is_empty() {
        release(&p)?;
    }
    let out = match fs.as_str() {
        // e2fsck: 1 = problems were repaired.
        "ext4" | "ext3" | "ext2" => match std::process::Command::new("e2fsck").args(["-f", "-p", device]).status() {
            Ok(s) if s.code() == Some(0) || s.code() == Some(1) => Ok(String::new()),
            _ => Err(anyhow!("e2fsck could not repair everything")),
        },
        "vfat" => run("fsck.vfat", &["-a", device]),
        "exfat" => run("fsck.exfat", &["-y", device]),
        "ntfs" => run("ntfsfix", &[device]),
        "btrfs" => run("btrfs", &["check", "--readonly", device]),
        "crypto_LUKS" => bail!("Unlock the partition in Files first, then check it."),
        _ => bail!("This kind of partition cannot be checked."),
    };
    match out {
        Ok(_) => Ok("The check is finished. No problems are left.".into()),
        Err(e) => bail!("Problems were found that could not be repaired: {e:#}"),
    }
}

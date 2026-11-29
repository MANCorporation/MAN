//! System updates from signed `.upd` files.
//!
//! Staging (running system): the new system is unpacked into the `@update`
//! subvolume, accounts and machine settings are carried over, its boot files
//! are prepared, and a one-time boot entry is set. At the restart, the
//! initramfs (`man-update` script) swaps `@update` in as `@system` and
//! restarts once more. The new system finishes in `man-update-finish.service`
//! and the user sees a notice after logging in. `/home` is never touched.
use crate::probe;
use crate::snapshots;
use crate::updfile::{self, PAYLOAD};
use crate::util::*;
use anyhow::{anyhow, bail, Context, Result};
use man_common::*;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TOP: &str = "/run/man-update/top";
const NEWROOT: &str = "/run/man-update/new";
/// In the running (old) system: the staged update waiting for the restart.
const STAGED: &str = "/var/lib/man/update-staged";
/// Kernel and initramfs used for the one boot that applies the update.
const UPDATE_BOOT: &str = "/boot/man-update";
/// In the new system: set by the initramfs after the swap.
const APPLIED: &str = "/var/lib/man/update-applied";
const INFO: &str = "/var/lib/man/update-info.json";
const HEADROOM: u64 = 2 << 30;

const STEPS: [&str; 6] = [
    "Checking the update",
    "Creating a snapshot",
    "Preparing the update area",
    "Unpacking the new system",
    "Moving your accounts and settings",
    "Preparing the restart",
];

fn step(i: usize) {
    emit(&Event::Step { index: i as u32 + 1, total: STEPS.len() as u32, title: STEPS[i].into() });
}

fn progress(fraction: f64, detail: &str) {
    emit(&Event::Progress { fraction: fraction.clamp(0.0, 1.0), detail: detail.into() });
}

pub fn current_version() -> String {
    if let Some(v) = read_to_string(VERSION_FILE).map(|s| s.trim().to_string()).filter(|s| valid_version(s)) {
        return v;
    }
    read_to_string("/etc/os-release")
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("VERSION_ID=").map(|v| v.trim_matches('"').to_string())))
        .filter(|v| valid_version(v))
        .unwrap_or_else(|| "10.0".into())
}

/// The release a TEST build was made after ("" on releases).
pub fn current_base() -> String {
    read_to_string(VERSION_BASE_FILE).map(|s| s.trim().to_string()).filter(|s| valid_version(s)).unwrap_or_default()
}

fn free_bytes(path: &str) -> u64 {
    query("df", &["--output=avail", "-B1", path]).and_then(|o| o.lines().nth(1).and_then(|l| l.trim().parse().ok())).unwrap_or(0)
}

fn targets(manifest: &UpdateManifest) -> Vec<UpdateTarget> {
    let disks = probe::disks().unwrap_or_default();
    let model = |disk: &str| disks.iter().find(|d| d.path == disk).map(|d| d.model.clone()).unwrap_or_else(|| disk.to_string());
    let mut out = vec![];
    match snapshots::system_device() {
        Ok(device) => {
            let disk = probe::live_disk().unwrap_or_default();
            let free = free_bytes("/");
            let need = manifest.installed_size + HEADROOM;
            let problem = if Path::new(ENCRYPT_PENDING).exists() {
                Some("Disk encryption is still running. Install the update after it has finished.".to_string())
            } else if free < need {
                Some(format!("Not enough free space: the update needs {}, {} is free.", human_size(need), human_size(free)))
            } else {
                None
            };
            out.push(UpdateTarget {
                model: model(&disk),
                disk,
                encrypted: device.starts_with("/dev/mapper/") || device.starts_with("/dev/dm-"),
                device,
                running: true,
                free,
                problem,
            });
        }
        Err(_) => {}
    }
    // Other MAN installations: shown, but only the running one can be updated.
    let running_disk = out.first().map(|t| t.disk.clone()).unwrap_or_default();
    for inst in probe::installs(&disks) {
        if inst.disk == running_disk {
            continue;
        }
        out.push(UpdateTarget {
            model: model(&inst.disk),
            disk: inst.disk.clone(),
            device: inst.device.clone(),
            encrypted: inst.encrypted,
            running: false,
            free: 0,
            problem: Some("Start this MAN installation and open the update file there to update it.".into()),
        });
    }
    out
}

/// An update for another processor would leave a system that cannot start.
fn check_arch(m: &UpdateManifest) -> Result<()> {
    if m.arch() != SYSTEM_ARCH {
        bail!("This update is for {} computers, but this MAN runs on {}. Download the update for {}.", m.arch(), SYSTEM_ARCH, SYSTEM_ARCH);
    }
    Ok(())
}

pub fn inspect(path: &str) -> Result<UpdateInfo> {
    let v = updfile::verify(path)?;
    check_arch(&v.manifest)?;
    let targets = targets(&v.manifest);
    let (current, base) = (current_version(), current_base());
    let newer = man_version_cmp(&v.manifest.version, &v.manifest.base, &current, &base).is_gt();
    Ok(UpdateInfo { targets, license: v.license, notes: v.notes, signed_by: v.signer, current_version: current, current_base: base, newer, manifest: v.manifest })
}

/// Stream the payload out of the .upd, hash it and unpack it into `dest`.
fn unpack(path: &str, m: &UpdateManifest, dest: &Path) -> Result<()> {
    let mut reader = Command::new("tar")
        .args(["-xOf", path, PAYLOAD])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("cannot read the update file")?;
    let mut unpacker = Command::new("tar")
        .args(["--zstd", "-xpf", "-", "--xattrs", "--xattrs-include=*", "--acls", "--numeric-owner", "-C"])
        .arg(dest)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .context("cannot start tar")?;
    let mut input = reader.stdout.take().unwrap();
    let mut output = unpacker.stdin.take().unwrap();
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut done: u64 = 0;
    let mut last = Instant::now() - Duration::from_secs(1);
    let mut write_err = None;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        if write_err.is_none() {
            if let Err(e) = output.write_all(&buf[..n]) {
                write_err = Some(e);
            }
        }
        done += n as u64;
        if last.elapsed() > Duration::from_millis(400) {
            last = Instant::now();
            let f = if m.payload_size > 0 { done as f64 / m.payload_size as f64 } else { 0.0 };
            progress(f * 0.98, &format!("{} of {}", human_size(done), human_size(m.payload_size)));
        }
    }
    drop(output);
    let rs = reader.wait()?;
    let mut err = String::new();
    if let Some(mut e) = unpacker.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let us = unpacker.wait()?;
    for l in err.lines().take(20) {
        log(&format!("  {l}"));
    }
    if updfile::hex(&hasher.finalize()) != m.payload_sha256 {
        bail!("The update file is damaged (checksum mismatch). Download it again.");
    }
    if !rs.success() {
        bail!("The update file could not be read completely.");
    }
    if let Some(e) = write_err {
        bail!("Unpacking failed: {e}. {}", err.lines().last().unwrap_or(""));
    }
    if !us.success() {
        bail!("Unpacking the new system failed: {}", err.lines().last().unwrap_or("tar error"));
    }
    progress(1.0, "Unpacked");
    Ok(())
}

// ─────────────────────────── Carrying the machine over ───────────────────────────

/// Machine-specific files and folders kept from the running system.
const KEEP: &[&str] = &[
    "etc/fstab", "etc/crypttab", "etc/hostname", "etc/hosts", "etc/machine-id", "etc/localtime", "etc/timezone",
    "etc/default/keyboard", "etc/default/locale", "etc/locale.conf", "etc/vconsole.conf", "etc/adjtime",
    "etc/gdm3/daemon.conf", "etc/subuid", "etc/subgid", "etc/sudoers.d", "etc/NetworkManager/system-connections",
    "etc/dconf/db/local.d", "etc/man/snapshots.conf", "etc/cryptsetup-initramfs/conf-hook", "etc/sysusers.d/man.conf",
    "etc/tmpfiles.d/man.conf", "etc/systemd/system/emergency.service.d", "etc/systemd/system/rescue.service.d",
    "etc/ssh/ssh_host_rsa_key", "etc/ssh/ssh_host_rsa_key.pub", "etc/ssh/ssh_host_ecdsa_key", "etc/ssh/ssh_host_ecdsa_key.pub",
    "etc/ssh/ssh_host_ed25519_key", "etc/ssh/ssh_host_ed25519_key.pub",
    "var/lib/AccountsService", "var/lib/bluetooth", "var/lib/NetworkManager", "var/lib/flatpak", "var/lib/dbus/machine-id",
    "var/lib/clamav",
    // Printers set up on this computer (and their drivers' settings).
    "etc/cups/printers.conf", "etc/cups/classes.conf", "etc/cups/ppd", "etc/cups/lpoptions",
    "usr/local", "opt",
];

fn copy_over(old: &Path, new: &Path, rel: &str) -> Result<()> {
    let src = old.join(rel);
    if std::fs::symlink_metadata(&src).is_err() {
        return Ok(());
    }
    let dst = new.join(rel);
    if let Ok(meta) = std::fs::symlink_metadata(&dst) {
        if meta.is_dir() && !meta.file_type().is_symlink() {
            std::fs::remove_dir_all(&dst)?;
        } else {
            std::fs::remove_file(&dst)?;
        }
    }
    std::fs::create_dir_all(dst.parent().unwrap())?;
    // Same Btrfs file system: reflinks make even large folders instant.
    run("cp", &["-a", "--reflink=auto", src.to_str().unwrap(), dst.to_str().unwrap()])?;
    Ok(())
}

fn read_db(path: &Path) -> Vec<String> {
    read_to_string(path).map(|t| t.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// Accounts: the running system decides for every account it has; the new
/// system only adds accounts it introduces (new system users), never the
/// live session's accounts or anything colliding with an existing id.
fn merge_accounts(old_root: &Path, new: &Path) -> Result<()> {
    const LIVE_ONLY: &[&str] = &["MANInstaller", OOBE_USER];
    let id_of = |line: &str| line.split(':').nth(2).map(String::from).unwrap_or_default();
    for (file, has_id) in [("etc/passwd", true), ("etc/group", true), ("etc/shadow", false), ("etc/gshadow", false)] {
        let old = read_db(&old_root.join(file));
        let fresh = read_db(&new.join(file));
        let name = |l: &String| l.split(':').next().unwrap_or("").to_string();
        let old_names: Vec<String> = old.iter().map(name).collect();
        let old_ids: Vec<String> = if has_id { old.iter().map(|l| id_of(l)).collect() } else { vec![] };
        let mut out = old.clone();
        for l in &fresh {
            let n = name(l);
            if old_names.contains(&n) || LIVE_ONLY.contains(&n.as_str()) {
                continue;
            }
            if has_id && old_ids.contains(&id_of(l)) {
                info(format!("Skipping new account {n}: its id is already used"));
                continue;
            }
            out.push(l.clone());
        }
        // shadow/gshadow entries only for accounts that exist.
        let target = new.join(file);
        let meta = std::fs::metadata(&target).ok();
        write_file(&target, &(out.join("\n") + "\n"), meta.map(|m| std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o7777).unwrap_or(0o644))?;
        if !has_id {
            let _ = run("chgrp", &["shadow", target.to_str().unwrap()]);
        }
    }
    Ok(())
}

fn migrate(new: &Path) -> Result<()> {
    migrate_from(Path::new("/"), new)
}

/// Carry the machine (accounts, settings, kept data) from the system at
/// `old` over to the new system at `new` (also used when MAN Recovery
/// reinstalls MAN).
pub fn migrate_from(old: &Path, new: &Path) -> Result<()> {
    for (i, rel) in KEEP.iter().enumerate() {
        progress(i as f64 / KEEP.len() as f64 * 0.8, &format!("/{rel}"));
        copy_over(old, new, rel)?;
    }
    progress(0.85, "Accounts");
    merge_accounts(old, new)?;
    // The live session's leftovers never belong on an installed system.
    let _ = std::fs::remove_file(new.join("etc/sudoers.d/90-maninstaller"));
    let _ = std::fs::remove_file(new.join("etc/polkit-1/rules.d/49-man-live.rules"));
    let _ = std::fs::remove_dir_all(new.join("home/MANInstaller"));
    for f in ["etc/skel/.face", "etc/skel/.face.icon"] {
        let _ = std::fs::remove_file(new.join(f));
    }
    Ok(())
}

// ─────────────────────────── Boot preparation ───────────────────────────

pub(crate) fn separate_boot() -> bool {
    query("findmnt", &["-n", "-o", "FSTYPE", "--mountpoint", "/boot"]).is_some()
}

fn running_kernel() -> Result<String> {
    Ok(run("uname", &["-r"])?.trim().to_string())
}

/// Package name of a kept .deb (`<package>.deb`) when it is still installed.
fn still_installed(deb: &Path) -> Option<String> {
    let pkg = deb.file_stem()?.to_str()?.to_string();
    query("dpkg-query", &["-W", "-f=${Status}", &pkg]).filter(|s| s.ends_with("install ok installed")).map(|_| pkg)
}

/// .deb apps installed with "Keep After MAN Updates": install them again in
/// the new system. The saved packages (and those they pulled in, as apt's
/// download cache) make this work offline when nothing changed; anything
/// else comes from the apt sources. Not fatal: if it fails, the new system
/// tries again when it starts (man-kept-debs.service).
fn reinstall_kept(new: &Path) {
    let dir = Path::new(KEPT_DEBS);
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut debs = vec![];
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "deb") {
            match still_installed(&p) {
                Some(_) => debs.push(format!("{KEPT_DEBS}/{}", e.file_name().to_string_lossy())),
                // Removed since: forget it.
                None => {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
    }
    let rel = KEPT_DEBS.trim_start_matches('/');
    if copy_over(Path::new("/"), new, rel).is_err() || debs.is_empty() {
        return;
    }
    progress(0.2, "Reinstalling kept apps");
    let _ = copy_over(Path::new("/"), new, "var/lib/apt/lists");
    // Name resolution for apt: resolv.conf points into /run, a fresh tmpfs here.
    if let (Ok(text), Ok(target)) = (std::fs::read_to_string("/etc/resolv.conf"), std::fs::read_link(new.join("etc/resolv.conf"))) {
        let inside = if target.is_absolute() { new.join(target.strip_prefix("/").unwrap_or(&target)) } else { new.join("etc").join(target) };
        let _ = std::fs::create_dir_all(inside.parent().unwrap_or(new));
        let _ = std::fs::write(inside, text);
    }
    // No snapshot hook and no services starting inside the update.
    let conf = new.join("etc/apt/apt.conf.d/99man-update-staging");
    let policy = new.join("usr/sbin/policy-rc.d");
    let _ = std::fs::write(&conf, "#clear DPkg::Pre-Invoke;\n");
    let had_policy = policy.exists();
    if !had_policy {
        let _ = write_file(policy.clone(), "#!/bin/sh\nexit 101\n", 0o755);
    }
    let _ = std::fs::create_dir_all(new.join(rel).join("archives/partial"));
    let archives = format!("Dir::Cache::Archives={KEPT_DEBS}/archives/");
    let mut args = vec![new.to_str().unwrap(), "apt-get", "install", "-y", "--no-install-recommends", "-o", &archives];
    args.extend(debs.iter().map(String::as_str));
    let out = Command::new("chroot").args(&args).env("DEBIAN_FRONTEND", "noninteractive").stdin(Stdio::null()).output();
    let ok = out.as_ref().is_ok_and(|o| o.status.success());
    if let Ok(o) = &out {
        for l in String::from_utf8_lossy(&o.stdout).lines().chain(String::from_utf8_lossy(&o.stderr).lines()) {
            info(l);
        }
    }
    let _ = std::fs::remove_file(&conf);
    if !had_policy {
        let _ = std::fs::remove_file(&policy);
    }
    if !ok {
        info("The kept apps could not be installed now; the new system tries again when it starts.");
        let _ = std::fs::write(new.join(rel).join("pending"), debs.join("\n") + "\n");
    }
}

/// .deb apps the user uninstalled in Settings → Apps (man-apps writes them to
/// /var/lib/man/removed-debs): remove them from the new system too, so they
/// do not come back with the update. Not fatal.
fn remove_uninstalled(new: &Path) {
    const LIST: &str = "var/lib/man/removed-debs";
    let names: Vec<String> = read_db(&Path::new("/").join(LIST))
        .into_iter()
        .filter(|n| n.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)))
        .collect();
    if names.is_empty() || copy_over(Path::new("/"), new, LIST).is_err() {
        return;
    }
    let installed: Vec<String> = names
        .into_iter()
        .filter(|n| {
            query("chroot", &[new.to_str().unwrap(), "dpkg-query", "-W", "-f=${Status}", n])
                .is_some_and(|s| s.ends_with("install ok installed"))
        })
        .collect();
    if installed.is_empty() {
        return;
    }
    progress(0.25, "Removing apps you uninstalled");
    let conf = new.join("etc/apt/apt.conf.d/99man-update-staging");
    let policy = new.join("usr/sbin/policy-rc.d");
    let _ = std::fs::write(&conf, "#clear DPkg::Pre-Invoke;\n");
    let had_policy = policy.exists();
    if !had_policy {
        let _ = write_file(policy.clone(), "#!/bin/sh\nexit 101\n", 0o755);
    }
    let mut args = vec![new.to_str().unwrap(), "apt-get", "remove", "-y", "-q"];
    args.extend(installed.iter().map(String::as_str));
    let out = Command::new("chroot").args(&args).env("DEBIAN_FRONTEND", "noninteractive").stdin(Stdio::null()).output();
    if let Ok(o) = &out {
        for l in String::from_utf8_lossy(&o.stdout).lines().chain(String::from_utf8_lossy(&o.stderr).lines()) {
            info(l);
        }
    }
    let _ = std::fs::remove_file(&conf);
    if !had_policy {
        let _ = std::fs::remove_file(&policy);
    }
}

/// Inside the new system: purge installer-only packages, build initramfs
/// images and the boot menu it will use after the swap.
fn prepare_new_system(dev: &str, new: &Path, mounts: &mut Mounts) -> Result<()> {
    mounts.mount("/dev", &new.join("dev"), &["--bind"])?;
    mounts.mount("devpts", &new.join("dev/pts"), &["-t", "devpts"])?;
    mounts.mount("proc", &new.join("proc"), &["-t", "proc"])?;
    mounts.mount("sysfs", &new.join("sys"), &["-t", "sysfs"])?;
    mounts.mount("tmpfs", &new.join("run"), &["-t", "tmpfs"])?;
    if Path::new("/run/udev").is_dir() {
        mounts.mount("/run/udev", &new.join("run/udev"), &["--bind"])?;
    }
    mounts.mount(dev, &new.join(".snapshots"), &["-o", "subvol=@snapshots"])?;
    if separate_boot() {
        mounts.mount("/boot", &new.join("boot"), &["--bind"])?;
    }
    if Path::new("/boot/efi").is_dir() && query("findmnt", &["-n", "--mountpoint", "/boot/efi"]).is_some() {
        mounts.mount("/boot/efi", &new.join("boot/efi"), &["--bind"])?;
    }
    // MAN Recovery from the new system while it still has the installer;
    // its kernel is added once the new system's initramfs is built.
    progress(0.05, "Preparing MAN Recovery");
    let top = Path::new(TOP);
    let recovery_started = match crate::recovery::begin(top, new) {
        Ok(()) => true,
        Err(e) => {
            info(format!("Warning: MAN Recovery will not be updated: {e:#}"));
            false
        }
    };
    progress(0.1, "Removing installer-only software");
    if query("chroot", &[new.to_str().unwrap(), "dpkg-query", "-W", "-f=${Status}", "man-installer"]).is_some_and(|s| s.contains("installed")) {
        let _ = chroot(new, &["dpkg", "--purge", "man-installer"]);
    }
    reinstall_kept(new);
    remove_uninstalled(new);
    progress(0.3, "Building the boot image (initramfs)");
    let kernels: Vec<String> = std::fs::read_dir(new.join("usr/lib/modules"))?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|v| new.join("boot").join(format!("vmlinuz-{v}")).exists())
        .collect();
    if kernels.is_empty() {
        bail!("The update contains no kernel.");
    }
    for v in &kernels {
        let mode = if new.join(format!("boot/initrd.img-{v}")).exists() { "-u" } else { "-c" };
        chroot(new, &["update-initramfs", mode, "-k", v])?;
    }
    if recovery_started {
        let boot = separate_boot().then(|| new.join("boot"));
        if let Err(e) = crate::recovery::finish(top, new, boot.as_deref(), &|f, d| progress(0.4 + f * 0.3, d)) {
            info(format!("Warning: MAN Recovery was not updated: {e:#}"));
        }
    }
    progress(0.75, "Writing the boot menu");
    // GRUB seen from inside the new system calls it @update; after the swap
    // it is @system.
    let out = "/boot/grub/grub.cfg.man-update";
    chroot(new, &["grub-mkconfig", "-o", out])?;
    let cfg = new.join(out.trim_start_matches('/'));
    let text = std::fs::read_to_string(&cfg)?.replace("@update", "@system");
    std::fs::write(&cfg, text)?;
    if !separate_boot() {
        // Plain layout: the menu lives inside the subvolume itself.
        std::fs::rename(&cfg, new.join("boot/grub/grub.cfg"))?;
    }
    Ok(())
}

/// In the running system: a kernel + initramfs with the swap step, and a
/// one-time boot entry for them.
fn prepare_update_boot(id: &str, version: &str) -> Result<()> {
    let k = running_kernel()?;
    let _ = std::fs::remove_dir_all(UPDATE_BOOT);
    std::fs::create_dir_all(UPDATE_BOOT)?;
    std::fs::copy(format!("/boot/vmlinuz-{k}"), format!("{UPDATE_BOOT}/vmlinuz")).context("the running kernel was not found in /boot")?;
    progress(0.2, "Building the update boot image");
    run("mkinitramfs", &["-o", &format!("{UPDATE_BOOT}/initrd.img"), &k])?;
    write_file(STAGED, &format!("ID={id}\nVERSION={version}\n"), 0o644)?;
    progress(0.7, "Adding the one-time boot entry");
    run("update-grub", &[])?;
    run("grub-reboot", &["man-update"])?;
    Ok(())
}

fn discard_staged(top: &Path) {
    if top.join("@update").exists() {
        let _ = snapshots::delete_subvolume_tree(top, "@update");
    }
    let _ = std::fs::remove_file(STAGED);
    let _ = std::fs::remove_dir_all(UPDATE_BOOT);
}

pub fn stage(path: &str, device: &str, take_snapshot: bool) -> Result<String> {
    step(0);
    if query("id", &["-u"]).as_deref() != Some("0") {
        bail!("Updates must be installed by the system helper.");
    }
    let v = updfile::verify(path)?;
    let m = v.manifest;
    check_arch(&m)?;
    info(format!("Update {} {} (signed by {}), payload {}", m.name, m.version, v.signer, m.payload_sha256));
    let current = current_version();
    if man_version_cmp(&m.version, &m.base, &current, &current_base()) != std::cmp::Ordering::Greater {
        bail!("MAN {} is not newer than the installed MAN {}.", m.version, current);
    }
    let target = targets(&m).into_iter().find(|t| t.device == device).ok_or_else(|| anyhow!("The chosen installation was not found."))?;
    if !target.running {
        bail!("Only the running MAN installation can be updated.");
    }
    if let Some(p) = target.problem {
        bail!("{p}");
    }
    let dev = snapshots::system_device()?;
    progress(1.0, "The update is genuine");

    step(1);
    if take_snapshot {
        let s = snapshots::create(&format!("Before update to MAN {}", m.version), "pre-update", false)?;
        info(format!("Snapshot {} created", s.id));
        progress(1.0, "Snapshot created");
    } else {
        progress(1.0, "Skipped");
    }

    step(2);
    let mut mounts = Mounts::default();
    let top = PathBuf::from(TOP);
    mounts.mount(&dev, &top, &["-o", "subvolid=5"])?;
    discard_staged(&top);
    run("btrfs", &["subvolume", "create", top.join("@update").to_str().unwrap()])?;
    progress(1.0, "Update area ready");

    let result = (|| -> Result<()> {
        step(3);
        unpack(path, &m, &top.join("@update"))?;

        step(4);
        let new = PathBuf::from(NEWROOT);
        let mut inner = Mounts::default();
        inner.mount(&dev, &new, &["-o", "subvol=@update"])?;
        migrate(&new)?;
        // Boot parameter and file names: no spaces ("10-TEST-5-20261024-…").
        let id = format!("{}-{}", version_file_name(&m.version), snapshot_id(now()));
        write_file(new.join(VERSION_FILE.trim_start_matches('/')), &format!("{}\n", m.version), 0o644)?;
        let base_file = new.join(VERSION_BASE_FILE.trim_start_matches('/'));
        if m.base.is_empty() {
            let _ = std::fs::remove_file(&base_file);
        } else {
            write_file(base_file, &format!("{}\n", m.base), 0o644)?;
        }
        let info_json = serde_json::to_string(&LastUpdate { version: m.version.clone(), previous: current.clone(), date: rfc3339(now()) })?;
        write_file(new.join(INFO.trim_start_matches('/')), &info_json, 0o644)?;
        write_file(new.join("var/lib/man/update-ready"), &format!("{id}\n"), 0o644)?;
        progress(0.9, "Preparing the new system");
        prepare_new_system(&dev, &new, &mut inner)?;
        inner.release();

        step(5);
        prepare_update_boot(&id, &m.version)?;
        progress(1.0, "Ready");
        Ok(())
    })();
    if let Err(e) = result {
        info("Removing the incomplete update");
        mounts.release();
        let mut again = Mounts::default();
        if again.mount(&dev, &top, &["-o", "subvolid=5"]).is_ok() {
            discard_staged(&top);
        }
        let _ = run("update-grub", &[]);
        return Err(e);
    }
    mounts.release();
    Ok(format!("MAN {} is ready to install. Restart the computer to finish.", m.version))
}

const GRUB_REFRESH: &str = "/usr/libexec/man/man-grub-refresh";

/// New system, first start after the swap (man-update-finish.service).
pub fn finish() -> Result<()> {
    if !Path::new(APPLIED).exists() {
        return Ok(());
    }
    // The fstab is kept from the old system; older installers gave /boot only 10 s.
    if let Some(fstab) = read_to_string("/etc/fstab") {
        let fixed = without_old_device_timeout(&fstab);
        if fixed != fstab {
            write_file("/etc/fstab", &fixed, 0o644)?;
            let _ = run("systemctl", &["daemon-reload"]);
            info("Gave the boot partitions more time to appear at start.");
        }
    }
    // update-grub below must write to the real boot partition.
    ensure_boot_mounted();
    let _ = std::fs::remove_dir_all(UPDATE_BOOT);
    let _ = std::fs::remove_file("/boot/grub/grub.cfg.man-update");
    let _ = std::fs::remove_file(STAGED);
    if let Some(text) = read_to_string(INFO) {
        write_file(LAST_UPDATE, &text, 0o644)?;
        let _ = std::fs::remove_file(INFO);
    }
    std::fs::remove_file(APPLIED)?;
    // The update may bring a newer MAN GRUB (man-grub): onto the EFI partition.
    if Path::new(GRUB_REFRESH).exists() {
        if let Err(e) = run(GRUB_REFRESH, &[]) {
            info(format!("Warning: could not refresh the boot loader: {e:#}"));
        }
    }
    if let Err(e) = run("update-grub", &[]) {
        info(format!("Warning: could not refresh the boot menu: {e:#}"));
    }
    info("Update finished.");
    Ok(())
}

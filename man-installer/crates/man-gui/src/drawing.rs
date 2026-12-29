//! How the windows are drawn.

use std::fs;
use std::path::Path;

/// What every MAN window does first.
pub fn start() {
    if std::env::var_os("GSK_RENDERER").is_none() && !has_gpu(Path::new("/sys/class/drm")) {
        // Nothing else runs yet. The graphics library would have the processor compile a
        // program for every effect: the first dialog with new ones came after 8 seconds.
        // GTK's own drawing has nothing to compile.
        std::env::set_var("GSK_RENDERER", "cairo");
    }
    crate::i18n::init();
}

/// Is there a graphics driver that draws by itself? Without one there is no render node,
/// and a virtual computer's has it only when it passes drawing on to the real one.
fn has_gpu(drm: &Path) -> bool {
    let Ok(all) = fs::read_dir(drm) else { return false };
    all.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("renderD")).any(|e| {
        let device = e.path().join("device");
        let parts = fs::read_dir(&device).into_iter().flatten().flatten().filter(|p| p.file_name().to_string_lossy().starts_with("virtio")).map(|p| p.path());
        // The first of virtio's feature bits is 3D.
        match std::iter::once(device.clone()).chain(parts).find_map(|d| fs::read_to_string(d.join("features")).ok()) {
            Some(bits) => bits.starts_with('1'),
            None => true,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_graphics_driver() {
        let d = std::env::temp_dir().join(format!("man-drm-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        assert!(!has_gpu(&d), "no graphics at all");
        fs::create_dir_all(d.join("card0/device")).unwrap();
        assert!(!has_gpu(&d), "only a picture memory");
        let virt = d.join("renderD128/device/virtio0");
        fs::create_dir_all(&virt).unwrap();
        fs::write(virt.join("features"), "0100\n").unwrap();
        assert!(!has_gpu(&d), "a virtual computer without 3D");
        fs::write(virt.join("features"), "1100\n").unwrap();
        assert!(has_gpu(&d), "a virtual computer with 3D");
        fs::write(virt.join("features"), "0100\n").unwrap();
        fs::create_dir_all(d.join("renderD129/device")).unwrap();
        assert!(has_gpu(&d), "a real one beside it");
        fs::remove_dir_all(&d).unwrap();
    }
}

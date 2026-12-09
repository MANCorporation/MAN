# Verse in MAN

Verse is MAN Corporation's music player (github.com/MANCorporation/Verse, a private
repository; its code is not kept here, only how MAN packages it). Package `verse`:
`/usr/bin/verse`, `com.man.Verse.desktop` (the window's app id, so the dock shows its
icon) and the icon from the Verse checkout. Verse 0.2.0's Linux part (in its own
repository): the app id, MPRIS (`src/mpris.rs`, so the MAN Bar shows the song with its
own title and cover and its buttons use Verse's queue), no extra title strip under the
system's title bar, and page errors in Verse's output.

- PC: `vm-build.sh` builds and tests it in the PC build VM (`src/bx-deps.sh`), against
  the image's WebKitGTK 2.52.6.
- ARM64 / Apple: `build-arm64.sh` cross-builds on the PC against
  `lfs/arm64/sysroot-verse` (Debian snapshot 20261101, the images' date).
- Playback needs `gstreamer1.0-libav` for AAC/M4A files (YouTube uses VP9/Opus/AV1,
  which the images already play). PC image: with `libavfilter11` and `libswscale9`
  (8.1.2, from snapshot 20260923); ARM/Apple images: only the plugin (1.28.8, its
  9.0.2 libraries are there). The debs land in `debs/` (not in git).

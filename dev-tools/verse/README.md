# Verse in MAN

Verse is MAN Corporation's music player (github.com/MANCorporation/Verse, a private
repository; its code is not kept here, only how MAN packages it). Package `verse`:
`/usr/bin/verse`, `com.man.Verse.desktop` (the window's app id, so the dock shows its
icon) and the icon from the Verse checkout. Verse 0.2.0's Linux part (in its own
repository): the app id, MPRIS (`src/mpris.rs`, so the MAN Bar shows the song with its
own title and cover and its buttons use Verse's queue; inside the YouTube frame a small
script makes WebKit's own player for the page, which the media keys go to, use Verse's
previous/next and song too), no extra title strip under the
system's title bar, and page errors in Verse's output.

- PC: `build-amd64.sh` builds it on the PC itself against `lfs/.vmtest/sysroot-verse-amd64`
  (the image's Debian 13 files, WebKitGTK 2.52.6; how to make it is in the script).
  `vm-build.sh` does it in the PC build VM (`src/bx-deps.sh`) and also runs the tests.
- ARM64 / Apple: `build-arm64.sh` cross-builds on the PC against
  `lfs/arm64/sysroot-verse` (Debian snapshot 20261101, the images' date).
- Playback needs `gstreamer1.0-libav` for AAC/M4A files (YouTube uses VP9/Opus/AV1,
  which the images already play). PC image: with `libavfilter11` and `libswscale9`
  (8.1.2, from snapshot 20260923); ARM/Apple images: only the plugin (1.28.8, its
  9.0.2 libraries are there). The debs land in `debs/` (not in git).

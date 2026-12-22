# Marquee on MAN

Marquee (https://github.com/MANCorporation/Marquee, MAN Corporation's own) is built from the
commit in `build.sh`. MAN adds:

- **`marquee` command**: `man-installer/crates/man-gui/src/marquee.rs`. Opening the app asks:
  open the media centre, or share on this network. Sharing is an Adwaita window (libraries,
  folders and files, on/off), with no web browser.
- **`share-on-man.patch`** for `marquee-share`, which runs as the user service
  `marquee-share.service`:
  - no web page and no `/admin` addresses: its admin page accepted requests from any
    website the user opened (`Access-Control-Allow-Origin: *`, no check of the origin), so a
    website could list folders and add a library that shares them. Libraries change only
    through `~/.config/marquee-share/libraries.json`, which it watches;
  - hidden files and folders are never served, links cannot lead out of a shared folder,
    and only the library's kind of files is served;
  - **only on networks it was turned on for** (`src/networks.rs`, `~/.config/marquee-share/networks.json`):
    "Share on This Network" in the window is about the network the computer is on now. Elsewhere
    it neither announces itself nor answers (403). Computers from before 3.23 have no list yet:
    sharing has to be turned on once more, at home.
- **Subtitles and sound tracks** in the player: `S` goes through the subtitles (inside the video,
  or files next to it: `Film.srt`, `Film.cs.srt`), `A` through the sound tracks. Text is drawn by
  FFmpeg's libass (every script the computer has a font for), pictures (Blu-ray, DVD) are laid over.
- **tiny_http** with one line fixed (`tiny_http.patch`): a burst of connections could leave one
  waiting forever behind connections that are kept open.

The protocol is unchanged: UDP 48765 announcements and HTTP on 8765. Any Marquee on the
network can use it, without a password (the sharing window says so).

Packed by `man-installer/packaging/build-debs.sh` as package `marquee`.

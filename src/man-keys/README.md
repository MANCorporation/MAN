# MAN shortcut keys

Choose the **shortcut key** (copy, paste, undo, …) and the **Super key** (launcher, Activities, desktops). Both choices are offered in MAN Setup (the pages "Your Shortcut Key" and "Your Super Key") and in Settings → Keyboard → Shortcut Keys. The choice applies to the whole computer.

- `man-keysd`: the root daemon. It is the only program that talks to keyd. Its header explains the design and the security rules.
- `man-keys`: the command line client (`man-keys info`, `man-keys set alt super`).
- `man-keysd --print S U`: prints the keyd configuration for a choice.

## The six layouts (left-hand keys only; right Alt is never changed)

| Shortcut | Super | What changes |
|---|---|---|
| ctrl | super | nothing (no keyd configuration) |
| ctrl | alt | Alt and Super swap |
| alt | super | Alt is the Mac-style Command key (Ctrl, plus the extras below) |
| alt | ctrl | Alt is Command, Ctrl is Super, the Super key is Ctrl |
| super | ctrl | Super/⌘ is Command, Ctrl is Super (Mac style, the default on Apple hardware), Alt stays |
| super | alt | Super/⌘ is Command, Alt is Super, Ctrl stays |

When the shortcut key is Alt or Super, it works as Mac-style Command. That key acts as Ctrl, with these extras:
- Tab switches apps.
- Space opens the launcher.
- ←/→ go to the start or end of the line, ↑/↓ to the start or end of the text.
- F4 closes the window.
- In a terminal, copy and paste work, and Cmd+. stops the program. MAN Shell tells the daemon when a terminal is focused.

When Ctrl is the Super key, Ctrl+←/→ changes desktop, as on a Mac. Tapping Ctrl still opens the launcher.

The defaults are (super, ctrl) on Apple hardware or with an Apple keyboard, and (ctrl, super) otherwise. When a Mac keyboard is plugged in, MAN Shell offers to switch to Command.

## Build and install

    ./build-deb.sh 1.1        # debs/man-keys_1.1_all.deb (Depends: keyd, python3)

keyd comes from Debian (`debs/keyd_2.5.0-4_{amd64,arm64}.deb`, not in git). Nothing depends on man-keys, so images need both packages installed explicitly. Settings hides the Shortcut Keys group, and MAN Setup skips its two pages, when man-keysd does not answer.

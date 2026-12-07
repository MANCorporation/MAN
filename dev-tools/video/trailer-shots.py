#!/usr/bin/env python3
"""trailer-shots.py NAME [NAME..] — film trailer takes in the trailer VM
(dev-tools/video/trailer-vm.sh running, user alex logged in).

Each take: close alex's apps, run the take's preparation in the VM, film with
trailer-take.sh at slow-down F, send the commands (final-video time; live.py
stretches them by F), stop, and write takes/NAME/sheet.jpg (sped-up contact
sheet) for checking. 'vm CMD' runs CMD as root in the VM during the take;
AS runs a command as alex inside the session."""
import os, subprocess, sys, time

R = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
V = f'{R}/video/trailer'
AS = ('runuser -u alex -- env XDG_RUNTIME_DIR=/run/user/1002 '
      'DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1002/bus')
APPS = 'nautilus gnome-calculator gnome-music gnome-text-editor gnome-control-center loupe gnome-software gnome-clocks gnome-weather decibels'


def vm(cmd, t=60):
    """Run cmd in the VM's root shell; return its output as soon as it ends."""
    import socket, uuid
    mark = uuid.uuid4().hex[:8]
    so = socket.socket(socket.AF_UNIX)
    so.connect(f'{V}/T.dbg')
    so.settimeout(0.3)
    try:
        while so.recv(65536):
            pass
    except socket.timeout:
        pass
    so.sendall(f"{cmd}; echo END-{mark}-$((1+1))\n".encode())
    out, end = b'', time.time() + t
    while time.time() < end and f'END-{mark}-2'.encode() not in out:
        try:
            out += so.recv(65536)
        except socket.timeout:
            pass
    so.close()
    return out.decode(errors='replace')


def say(take, *cmds):
    subprocess.run([sys.executable, f'{R}/dev-tools/video/say.py', f'{V}/takes/{take}', *cmds], check=True)


# name: (F, preparation in the VM (root shell), commands)
TAKES = {
    'bar': (5, '', [
        'move 700 760 0.1', 'wait 0.4', 'move 95 1046 0.9', 'wait 0.35',
        'move 190 1046 0.45', 'wait 0.35', 'move 240 1046 0.35', 'wait 0.35', 'move 288 1046 0.35',
        'wait 0.35', 'move 336 1046 0.35', 'wait 0.35', 'move 384 1046 0.35', 'wait 0.35',
        'move 432 1046 0.35', 'wait 0.6']),
    'launcher': (5, '', [
        'move 700 700 0.1', 'wait 0.4', 'move 33 1046 0.8', 'wait 0.2', 'click', 'wait 0.9',
        'type calc', 'wait 0.6', 'move 594 375 0.6', 'wait 0.3', 'click', 'wait 1.5']),
    'calc': (5, 'film-run /usr/bin/gnome-calculator', [
        'move 1300 300 0.1', 'wait 0.5', 'type 2026*5', 'wait 0.3', 'key ret', 'wait 1.2']),
    'quick': (5, '', [
        'move 1200 700 0.1', 'wait 0.3', 'move 1705 1046 0.7', 'click', 'wait 0.8',
        'move 1700 850 0.5', 'drag 1830 850 0.7', 'wait 0.3', 'move 1600 975 0.5', 'click',
        'wait 1.0', 'click', 'wait 0.3', 'move 1800 910 0.5', 'wait 0.6']),
    'files': (5, 'film-run /usr/bin/nautilus --new-window', [
        'move 1300 800 0.1', 'wait 0.4', 'move 812 510 0.8', 'wait 0.2', 'dclick', 'wait 1.2',
        'move 1100 600 0.8', 'wait 0.6']),
    'notify': (5, '', [
        'move 1300 700 0.1', 'wait 0.5',
        f'vm {AS} gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications '
        "--method org.freedesktop.Notifications.Notify Calendar 0 org.gnome.Calendar 'Lunch with Sam' "
        "'Today at 12:30 at Café Luna' '[]' '{\"urgency\": <byte 2>}' 0",
        'wait 0.8', 'move 1760 70 0.9', 'wait 1.0']),
    'lock': (5, '', [
        'move 1300 700 0.1', 'wait 0.3', 'vm loginctl lock-sessions', 'wait 1.8', 'move 960 700 0.6',
        'type manvideo1', 'wait 0.3', 'key ret', 'wait 1.8']),
    'editor': (5, 'film-run /usr/bin/gnome-text-editor', [
        'move 1300 700 0.1', 'wait 0.3', 'move 900 450 0.6', 'click', 'wait 0.3',
        'type Hello from MAN.', 'wait 0.8']),
    'settings': (5, 'film-run /usr/bin/gnome-control-center man-bar', [
        'move 1300 700 0.1', 'wait 0.4', 'move 566 582 0.8', 'wait 0.2', 'click', 'wait 1.2',
        'move 1080 600 0.6', 'scroll 3', 'wait 0.8', 'scroll 3', 'wait 1.0']),
    'software': (5, 'film-run /usr/bin/gnome-software; sleep 30', [
        'move 1300 800 0.1', 'wait 0.4', 'move 960 500 0.8', 'wait 0.6', 'scroll 3', 'wait 0.8',
        'scroll 3', 'wait 0.8', 'move 700 600 0.6', 'wait 0.8']),
}


def film(name):
    F, prep, cmds = TAKES[name]
    vm(f"for a in {APPS}; do pkill -u alex -x $a 2>/dev/null; pkill -u alex -f ^/usr/bin/$a; done; sleep 3; "
       + (f'{prep}; ' if prep else '') + 'echo ok')
    time.sleep(8 if prep else 1)
    subprocess.run([f'{R}/dev-tools/video/trailer-take.sh', name, str(F)], check=True)
    for c in cmds:
        if c.startswith('vm '):
            vm(c[3:], 10)
        else:
            say(name, c)
    say(name, 'stop')
    T = f'{V}/takes/{name}'
    while not os.path.exists(f'{T}/cursor.json'):
        time.sleep(0.5)
    time.sleep(2)
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-i', f'{T}/take.mp4', '-vf',
                    f'setpts=PTS/{F},fps=6,scale=384:-1,tile=6x6', '-frames', '1', f'{T}/sheet.jpg'], check=True)
    print(name, 'done', flush=True)


if __name__ == '__main__':
    for n in sys.argv[1:]:
        film(n)

#!/bin/sh
# Installs or updates the Satchel Store's server part, next to the website on this computer.
#   sudo ./install.sh            install or update
#   sudo ./install.sh --remove   take it away (what people sent stays in /var/lib/satchel-store)
set -eu
SITE=${SITE:-mancorporation.com}
cd "$(dirname "$0")"
say() { printf '%s\n' "$@"; }
stop() { say "" "STOPPED: $*" >&2; exit 1; }
[ "$(id -u)" = 0 ] || stop "run it with sudo: sudo ./install.sh"
command -v systemctl >/dev/null || stop "this computer has no systemd"
command -v nginx >/dev/null || stop "nginx was not found on this computer. Is this the computer the website runs on?"

INCLUDE='include /etc/nginx/satchel-store.conf;'
HTTP=/etc/nginx/conf.d/satchel-store.conf
SAVED=$(mktemp -d /var/tmp/satchel-store-nginx.XXXXXX)
cp -a /etc/nginx "$SAVED/"
back() {   # nginx exactly as it was
    for f in $CHANGED; do cat "$SAVED$(echo "$f" | sed 's|^/etc||')" > "$f"; done
    for f in $HTTP /etc/nginx/satchel-store.conf; do
        if [ -e "$SAVED/nginx/${f#/etc/nginx/}" ]; then cp -a "$SAVED/nginx/${f#/etc/nginx/}" "$f"; else rm -f "$f"; fi
    done
}
CHANGED=
nginx -t 2>/dev/null || { nginx -t || true; stop "nginx had a mistake in its settings before this; nothing was changed"; }

if [ "${1:-}" = --remove ]; then
    systemctl disable --now satchel-store 2>/dev/null || true
    for f in $(grep -rlF "$INCLUDE" /etc/nginx 2>/dev/null | xargs -r -n1 readlink -f | sort -u); do
        CHANGED="$CHANGED $f"; grep -vF "$INCLUDE" "$f" > "$SAVED/new" || true; cat "$SAVED/new" > "$f"
    done
    rm -f $HTTP /etc/nginx/satchel-store.conf
    nginx -t 2>/dev/null || { back; stop "nginx did not like the change; its settings are as they were"; }
    systemctl reload nginx
    rm -rf /opt/satchel-store /etc/systemd/system/satchel-store.service; systemctl daemon-reload
    say "Removed. What people sent is still in /var/lib/satchel-store."
    exit 0
fi

case $(uname -m) in
    x86_64) BIN=satchel-store-server-x86_64 ;;
    aarch64) BIN=satchel-store-server-aarch64 ;;
    *) stop "there is no program for this processor ($(uname -m))" ;;
esac
sha256sum -c --quiet SHA256SUMS || stop "a file is damaged; copy the folder again"

say "1/3  the program"
id satchel-store >/dev/null 2>&1 || useradd --system --user-group --home-dir /var/lib/satchel-store --no-create-home --shell /usr/sbin/nologin satchel-store
install -d -m755 /opt/satchel-store
install -m755 $BIN /opt/satchel-store/satchel-store-server.new
mv /opt/satchel-store/satchel-store-server.new /opt/satchel-store/satchel-store-server
sed "s/OWNER_KEY/$(tr -d '[:space:]' < owner.pub)/" satchel-store.service > /etc/systemd/system/satchel-store.service
systemctl daemon-reload
systemctl enable satchel-store >/dev/null 2>&1
systemctl restart satchel-store
hello() { if command -v curl >/dev/null; then curl -fsS -m 10 "$@"; else shift $(($# - 1)); wget -qO- -T 10 "$1"; fi; }
n=0; until hello http://127.0.0.1:8790/store/api/hello 2>/dev/null | grep -q 'Satchel Store'; do
    n=$((n + 1)); [ $n -lt 20 ] || { journalctl -u satchel-store -n 15 --no-pager; stop "the program did not start (see above)"; }
    sleep 0.5
done

say "2/3  nginx"
install -m644 nginx.conf /etc/nginx/satchel-store.conf
install -d /etc/nginx/conf.d; install -m644 nginx-http.conf $HTTP
found=
for f in $(nginx -T 2>/dev/null | sed -n 's/^# configuration file \(.*\):$/\1/p' | xargs -r -n1 readlink -f | sort -u); do
    awk -v site="$SITE" '
        { line = $0; sub(/#.*/, "", line) }
        line ~ /^[ \t]*server_name[ \t]/ { n = split(line, w, /[ \t;]+/); for (i = 1; i <= n; i++) if (w[i] == site || w[i] == "www." site) hit = 1 }
        END { exit !hit }' "$f" || continue
    found=1
    grep -qF "$INCLUDE" "$f" && continue
    CHANGED="$CHANGED $f"
    awk -v site="$SITE" -v inc="$INCLUDE" '
        { print; line = $0; sub(/#.*/, "", line) }
        !open && line ~ /^[ \t]*server_name[ \t]/ { open = 1; hit = 0; match($0, /^[ \t]*/); pad = substr($0, 1, RLENGTH) }
        open { n = split(line, w, /[ \t;]+/); for (i = 1; i <= n; i++) if (w[i] == site || w[i] == "www." site) hit = 1
               if (line ~ /;/) { if (hit) print pad inc; open = 0 } }' "$f" > "$SAVED/new"
    cat "$SAVED/new" > "$f"
done
if [ -z "$found" ]; then
    # The site may answer to any name. Then it is the only one, or the default one.
    start='^[ \t]*server[ \t]*([{]|$)'
    all=$(nginx -T 2>/dev/null | sed -n 's/^# configuration file \(.*\):$/\1/p' | xargs -r -n1 readlink -f | sort -u)
    f=$(grep -lE "$start" $all || true)
    # With more websites it is the default one, when that has a file of its own.
    [ "$(cat $all | grep -cE "$start")" = 1 ] || f=$(grep -lE '^[ \t]*listen[ \t][^#]*default_server' $f || true)
    if [ "$(echo "$f" | grep -c .)" = 1 ] && [ "$(grep -cE "$start" "$f")" = 1 ]; then
        if ! grep -qF "$INCLUDE" "$f"; then
            CHANGED="$CHANGED $f"
            awk -v inc="$INCLUDE" '
                { print; line = $0; sub(/#.*/, "", line) }
                !done && !open && line ~ /^[ \t]*server[ \t]*([{]|$)/ { open = 1; match($0, /^[ \t]*/); pad = substr($0, 1, RLENGTH) }
                open && line ~ /[{]/ { print pad "    " inc; open = 0; done = 1 }' "$f" > "$SAVED/new"
            grep -qF "$INCLUDE" "$SAVED/new" && cat "$SAVED/new" > "$f" && found=1
        else
            found=1
        fi
    fi
fi
if [ -z "$found" ]; then
    say "" "The websites nginx has here:"
    nginx -T 2>/dev/null | grep -E '^# configuration file|^[ \t]*(server[ \t]*([{]|$)|listen|server_name|root)' | grep -vE 'mime.types|modules-enabled' | cut -c1-160
    back; stop "nginx has no website called $SITE here. The program runs; put this line into the website's server { } block yourself, after copying nginx.conf to /etc/nginx/satchel-store.conf and nginx-http.conf to $HTTP:   $INCLUDE"
fi
nginx -t 2>"$SAVED/said" || { cat "$SAVED/said"; back; stop "nginx did not like the change (see above); its settings are as they were"; }
systemctl reload nginx

say "3/3  asking it through the website"
sleep 1
if hello "https://$SITE/store/api/hello" 2>/dev/null | grep -q 'Satchel Store'; then
    say "" "Done. https://$SITE/store/api/hello answers."
else
    say "" "The program runs and nginx knows it, but https://$SITE/store/api/hello did not answer from here." "Open that address in a browser. If it shows {\"store\":\"Satchel Store\"...}, everything is fine."
fi
say "nginx's settings from before are in $SAVED." "What people send is in /var/lib/satchel-store: add it to your backups."

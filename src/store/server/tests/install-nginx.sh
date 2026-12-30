(apt-get update && apt-get install -y nginx-light) >/tmp/apt.log 2>&1 || (tail -5 /tmp/apt.log)
rm -rf /tmp/ins; cp -r /mnt/ins/satchel-store-server /tmp/ins; cd /tmp/ins; mkdir -p /srv/a; echo hi > /srv/a/index.html; rm -f /etc/nginx/sites-enabled/*
t() { echo "### $1"; systemctl restart nginx; sh install.sh 2>&1 | grep -vE "settings from|^$" | cut -c1-170; curl -s -m 5 http://127.0.0.1/store/api/hello | cut -c1-80; echo; echo "site: $(curl -s -m 5 http://127.0.0.1/)"; grep -c satchel-store.conf /etc/nginx/sites-enabled/s; }
two_sites() { printf 'server {\n    listen 80;\n    listen [::]:80;\n    server_name flatpak.mancorporation.com;\n    root /srv/f;\n}\n' > /etc/nginx/sites-enabled/flatpak; printf 'server {\n    listen 80 default_server;\n    listen [::]:80 default_server;\n    server_name _;\n    root /srv/a;\n}\n' > /etc/nginx/sites-enabled/s; }
mkdir -p /srv/f; echo flat > /srv/f/index.html; two_sites; cp /etc/nginx/sites-enabled/flatpak /tmp/f0; t two-sites-one-default; t two-sites-again
curl -s -H 'Host: mancorporation.com' http://127.0.0.1/store/api/hello; echo; echo "flatpak: $(curl -s -H 'Host: flatpak.mancorporation.com' http://127.0.0.1/)"; cmp /tmp/f0 /etc/nginx/sites-enabled/flatpak && echo flatpak-file-unchanged; cat /etc/nginx/sites-enabled/s; rm /etc/nginx/sites-enabled/flatpak
printf 'server {\n    listen 80 default_server;\n    root /srv/a;\n    server_name _;\n    location / { try_files $uri $uri/ =404; }\n}\n' > /etc/nginx/sites-enabled/s; t underscore; t again
printf '# server {\nserver\n{\n listen 80; root /srv/a;\n}\n' > /etc/nginx/sites-enabled/s; t noname
printf 'server { listen 80; root /srv/a; }\n' > /etc/nginx/sites-enabled/s; t oneline
printf 'server {\n listen 80; root /srv/a;\n}\nserver {\n listen 81; root /srv/a;\n}\n' > /etc/nginx/sites-enabled/s; cp /etc/nginx/sites-enabled/s /tmp/s0; t two; cmp /tmp/s0 /etc/nginx/sites-enabled/s && echo unchanged
echo END

#!/bin/sh
set -eu
exec unshare -n sh -eu <<'TEST'
ip link set lo up
dir=$(mktemp -d)
trap 'kill ${proxy:-} ${origin:-} 2>/dev/null || true; rm -rf "$dir"' EXIT
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=example.org \
    -addext subjectAltName=DNS:example.org -keyout "$dir/key.pem" -out "$dir/fullchain.pem" 2>/dev/null
{
    echo "pid $dir/nginx.pid; error_log stderr; events {}"
    echo "http { access_log off; client_body_temp_path $dir/body; proxy_temp_path $dir/proxy;"
    echo "fastcgi_temp_path $dir/fastcgi; uwsgi_temp_path $dir/uwsgi; scgi_temp_path $dir/scgi;"
    sed "s|/etc/portweir|$dir|g" nginx/portweir.conf
    echo '}'
} > "$dir/test.conf"
nginx -e stderr -p "$dir" -c "$dir/test.conf" -t
mkdir -p "$dir/site/api"
echo ok > "$dir/site/login"
echo ok > "$dir/site/api/status"
python3 -m http.server 8080 --bind 127.0.0.1 --directory "$dir/site" >/dev/null 2>&1 &
origin=$!
nginx -e stderr -p "$dir" -c "$dir/test.conf" -g 'daemon off;' &
proxy=$!
sleep 1
request() {
    curl -sS --noproxy '*' --cacert "$dir/fullchain.pem" --resolve example.org:443:127.0.0.1 \
        -o /dev/null -w '%{http_code}' "https://example.org/$1"
}
test "$(request login)" = 200
for i in 1 2 3 4; do request login >/dev/null; done
test "$(request login)" = 429
test "$(request api/status)" = 200
echo "HTTPS login 200 -> 429, API 200"
TEST

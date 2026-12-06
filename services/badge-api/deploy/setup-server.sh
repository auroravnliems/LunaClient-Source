#!/usr/bin/env bash
# Cài / cập nhật API huy hiệu trên VPS (chạy bằng user ubuntu, có sudo):
#   bash ~/luna-badge-api/deploy/setup-server.sh
# Chạy lại an toàn: chỉ build + thay binary + nạp lại cấu hình; tunnel đã có thì giữ nguyên.
set -euo pipefail

SRC="$HOME/luna-badge-api"
HOST="luna-badge.asgmc.net"
TUNNEL="luna-badge"

cd "$SRC"
# shellcheck disable=SC1091
source "$HOME/.cargo/env"
cargo build --release

sudo install -d -m 755 /opt/luna-badge
sudo install -m 755 target/release/luna-badge-api /opt/luna-badge/luna-badge-api
id lunabadge >/dev/null 2>&1 || sudo useradd --system --no-create-home --shell /usr/sbin/nologin lunabadge

sudo install -d -m 700 /etc/luna-badge
sudo install -m 644 deploy/luna-badge.service /etc/systemd/system/luna-badge.service
sudo systemctl daemon-reload
sudo systemctl enable luna-badge >/dev/null
sudo systemctl restart luna-badge

sudo install -m 644 deploy/luna-badge.asgmc.net.conf /etc/nginx/sites-available/luna-badge.asgmc.net.conf
sudo ln -sf /etc/nginx/sites-available/luna-badge.asgmc.net.conf /etc/nginx/sites-enabled/luna-badge.asgmc.net.conf
sudo nginx -t
sudo systemctl reload nginx

# Tunnel riêng cho site này (không đụng tunnel của site khác).
CERT=/root/.cloudflared/cert.pem
tunnel_id() {
  sudo cloudflared --origincert "$CERT" tunnel list -o json \
    | python3 -c "import json,sys; ids=[t['id'] for t in json.load(sys.stdin) if t['name']=='$TUNNEL']; print(ids[0] if ids else '')"
}
TID="$(tunnel_id)"
if [ -z "$TID" ]; then
  sudo cloudflared --origincert "$CERT" tunnel create "$TUNNEL"
  TID="$(tunnel_id)"
fi
if [ ! -f "/etc/cloudflared/$TID.json" ]; then
  sudo install -m 600 -o cloudflared -g cloudflared "/root/.cloudflared/$TID.json" "/etc/cloudflared/$TID.json"
fi
sudo cloudflared --origincert "$CERT" tunnel route dns "$TUNNEL" "$HOST" || true

sudo tee /etc/cloudflared/luna-badge.yml >/dev/null <<YML
# Tunnel riêng cho $HOST (services/badge-api/deploy/setup-server.sh).
tunnel: $TID
credentials-file: /etc/cloudflared/$TID.json
ingress:
  - hostname: $HOST
    service: http://127.0.0.1:8080
  - service: http_status:404
YML

sudo tee /etc/systemd/system/cloudflared-luna-badge.service >/dev/null <<UNIT
[Unit]
Description=Cloudflare Tunnel - $HOST (LunaClient badge API)
After=network-online.target nginx.service
Wants=network-online.target

[Service]
User=cloudflared
ExecStart=/usr/bin/cloudflared --no-autoupdate --config /etc/cloudflared/luna-badge.yml tunnel run
Restart=on-failure
RestartSec=5
NoNewPrivileges=true

[Install]
WantedBy=multi-user.target
UNIT
sudo systemctl daemon-reload
sudo systemctl enable --now cloudflared-luna-badge >/dev/null
sudo systemctl restart cloudflared-luna-badge

sleep 2
echo "luna-badge: $(systemctl is-active luna-badge), tunnel: $(systemctl is-active cloudflared-luna-badge)"
curl -fsS http://127.0.0.1:8095/health && echo

"""Dựng gói mod LunaClient cho app mobile (LunaClient Android / iOS, fork Amethyst).

App mobile KHÔNG nhúng mod (mã đóng; repo app công khai) mà đọc manifest trên máy chủ:
    https://luna.asgmc.net/download/mobile/luna-mobile.json
→ tạo hồ sơ Fabric "LunaClient <bản>" và tải mod theo SHA-256 (net.asgmc.lunaclient.LunaMobile ở app Android).

Chạy (tại thư mục project, sau build-mod.ps1):  python scripts/make-mobile-manifest.py [--mc 1.21.11]
Ra: %LOCALAPPDATA%\\LunaClientBuild\\mobile\\  (luna-mobile.json + jar). Đưa lên VPS cùng publish-release.ps1.
Cấu hình config/lunaclient.json giống hệt write_config của launcher desktop (crates/luna-core/src/ingame.rs).
"""
import argparse
import hashlib
import json
import os
import shutil
import sys
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASE_URL = "https://luna.asgmc.net/download/mobile/"
UA = {"User-Agent": "LunaClient-release-script"}
FABRIC_API = "P7dR8mSH"  # Modrinth, giống ingame.rs


def get_json(url: str):
    with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=60) as r:
        return json.load(r)


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--mc", default="1.21.11")
    ap.add_argument("--out", default=os.path.join(os.environ["LOCALAPPDATA"], "LunaClientBuild", "mobile"))
    a = ap.parse_args()
    out = Path(a.out)
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)

    loaders = get_json(f"https://meta.fabricmc.net/v2/versions/loader/{a.mc}")
    loader = next(x["loader"]["version"] for x in loaders if x["loader"].get("stable"))

    q = urllib.parse.urlencode({"game_versions": json.dumps([a.mc]), "loaders": json.dumps(["fabric"])})
    versions = get_json(f"https://api.modrinth.com/v2/project/{FABRIC_API}/version?{q}")
    rel = [v for v in versions if v["version_type"] == "release"] or versions
    if not rel:
        sys.exit(f"Modrinth không có Fabric API cho {a.mc}")
    f = next(x for x in rel[0]["files"] if x.get("primary")) if any(x.get("primary") for x in rel[0]["files"]) else rel[0]["files"][0]
    api_path = out / ".fabric-api.tmp"
    with urllib.request.urlopen(urllib.request.Request(f["url"], headers=UA), timeout=300) as r, open(api_path, "wb") as w:
        shutil.copyfileobj(r, w)
    if hashlib.sha512(api_path.read_bytes()).hexdigest() != f["hashes"]["sha512"]:
        sys.exit("Fabric API tải về sai SHA-512 của Modrinth")
    api_sha = sha256_file(api_path)
    api_path.unlink()

    mods = [{"file": f["filename"], "url": f["url"], "sha256": api_sha}]
    asset_dir = ROOT / "crates" / "luna-core" / "assets" / "mod"
    for src, name in ((asset_dir / f"lunaclient-{a.mc}.jar", "lunaclient-mod.jar"), (asset_dir / "lunaclient-assets.jar", "lunaclient-assets.jar")):
        if not src.is_file():
            sys.exit(f"Thiếu {src} — chạy scripts/build-mod.ps1 trước")
        sha = sha256_file(src)
        served = f"{src.stem}-{sha[:12]}.jar"
        shutil.copyfile(src, out / served)
        mods.append({"file": name, "url": BASE_URL + served, "sha256": sha})

    brands = json.loads((ROOT / "branding" / "brands.json").read_text(encoding="utf-8"))
    luna = next(b for b in brands["brands"] if b["id"] == "luna")
    ingame = brands["ingame"]
    version = json.loads((ROOT / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))["version"]
    config = {
        "brandId": luna["id"],
        "brandName": luna["name"],
        "accent": luna["accent"],
        "uiMode": "simple",
        "themeShade": "dark",
        "launcherVersion": f"{version}-mobile",
        "playerName": "",
        "servers": [{"name": s["name"], "address": s["address"], "description": s.get("description", "")} for s in brands["servers"]],
        "discordUrl": ingame.get("discordUrl", ""),
        "discordLabel": ingame.get("discordLabel", ""),
        "badgeApi": ingame.get("badgeApi", ""),
        "disabledModules": ingame.get("disabledModules", []),
    }
    manifest = {
        "schema": 1,
        "minecraft": a.mc,
        "fabricLoader": loader,
        "profileName": f"LunaClient {a.mc}",
        "mods": mods,
        "config": config,
    }
    (out / "luna-mobile.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Fabric loader {loader}, Fabric API {f['filename']}")
    for m in mods:
        print(f"  {m['file']:<40} {m['sha256'][:16]}…  {m['url']}")
    print(f"Đã dựng {out}")


if __name__ == "__main__":
    main()

"""Build the static homepage from GitHub release objects, one JSON object per line."""

import datetime as dt
from html import escape
import json
from pathlib import Path
import re
import shutil
import sys

DOCS = Path(__file__).resolve().parents[1] / "docs"
RELEASES = "https://github.com/HansonChan/AxisFrame/releases"
BEIJING = dt.timezone(dt.timedelta(hours=8))


def downloads(release):
    tag = release["tag_name"]
    base = f"AxisFrame-{tag[1:]}-"
    names = {
        "dmg": base + "macOS-arm64.dmg",
        "pkg": base + "macOS-arm64.pkg",
        "exe": base + "Windows-x64-Setup.exe",
        "zip": base + "Windows-x64-Portable.zip",
        "txt": "SHA256SUMS.txt",
    }
    uploaded = {
        a["name"]: a["browser_download_url"] for a in release["assets"]
        if a["state"] == "uploaded" and a["size"] > 0
    }
    missing = [name for name in names.values()
               if uploaded.get(name) != f"{RELEASES}/download/{tag}/{name}"]
    if missing:
        print(f"::warning::Skipping {tag}. Missing or invalid: {', '.join(missing)}")
        return None
    return {key: uploaded[name] for key, name in names.items()}


def summary(release):
    version = release["tag_name"][1:]
    body = re.sub(r"<!--.*?-->", "", release.get("body") or "", flags=re.S)
    for line in [*body.splitlines(), release.get("name") or ""]:
        line = re.sub(r"^[\s#>*+-]+", "", line)
        line = re.sub(r"!?\[([^\]]+)\]\([^)]+\)", r"\1", line)
        line = line.replace("**", "").replace("`", "").strip()
        line = line.removeprefix("AxisFrame 2.0").strip(" ·")
        line = re.sub(rf"^v?{re.escape(version)}(?:[\s·:：-]+|$)", "", line)
        if line in ("", "桌面版", "更新内容", "更新日志", "What's Changed"):
            continue
        sentence = re.split(r"(?<=[。！？])", line, maxsplit=1)[0]
        return sentence if len(sentence) <= 38 else sentence[:37] + "…"
    return "查看版本详情"


def history_row(release):
    tag = release["tag_name"]
    date = dt.datetime.fromisoformat(release["published_at"].replace("Z", "+00:00"))
    day = date.astimezone(BEIJING).date()
    return (f'<li><a href="{RELEASES}/tag/{tag}"><strong>{tag[1:]}</strong>'
            f'<time datetime="{day}">{day}</time><span>{escape(summary(release))}</span>'
            '<i aria-hidden="true">↗</i></a></li>')


def render(template, releases):
    stable = [r for r in releases if not r["draft"] and not r["prerelease"]
              and r["published_at"] and re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", r["tag_name"])]
    stable.sort(key=lambda r: r["published_at"], reverse=True)
    for index, release in enumerate(stable):
        links = downloads(release)
        if links:
            break
    else:
        raise ValueError("No complete stable release. Keep the existing Pages deployment.")

    # Keep the source page usable offline. Only replace explicitly marked fields.
    def replace(pattern, value):
        nonlocal template
        template, count = re.subn(pattern, lambda m: m[1] + value + m[2], template, flags=re.S)
        if count != 1:
            raise ValueError(f"Expected one homepage field: {pattern}")

    tag = release["tag_name"]
    links["page"] = f"{RELEASES}/tag/{tag}"
    for key, url in links.items():
        replace(f'(data-release="{key}" href=")[^"]*(")', escape(url))
    replace(r"(<!--version-->)[0-9.]+( )", tag[1:])
    rows = "\n".join(history_row(r) for r in stable[index:index + 3])
    replace(r"(<ol data-history>).*?(</ol>)", f"\n{rows}\n")
    return template


if __name__ == "__main__":
    output = Path(sys.argv[1])
    html = render((DOCS / "index.html").read_text(encoding="utf-8"), map(json.loads, sys.stdin))
    shutil.copytree(DOCS, output)
    (output / "index.html").write_text(html, encoding="utf-8")

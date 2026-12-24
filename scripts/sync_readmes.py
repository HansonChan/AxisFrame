"""Update only the download sections of both READMEs for the validated Pages tag."""

import re
import sys

from website import DOCS, RELEASES, release_urls

READMES = [DOCS.parent / name for name in ("README.md", "README_EN.md")]


def render_readme(text, tag):
    links = release_urls(tag)
    heading = re.compile(r"^(## (?:下载安装|Download and install) · ).+$", re.M)
    matches = list(heading.finditer(text))
    if len(matches) != 1:
        raise ValueError("Expected a single download heading")
    start = matches[0]
    end = text.find("\n## ", start.end())
    if end < 0:
        raise ValueError("Expected a section after downloads")
    section = text[start.end():end]
    for key, url in links.items():
        pattern = rf"\]\({re.escape(RELEASES)}/download/[^/\s)]+/[^/\s)]+\.{key}\)"
        section, count = re.subn(pattern, f"]({url})", section)
        if count != 1:
            raise ValueError(f"Expected one {key} link in the download section")
    title = f"{start[1]}[{tag[1:]}]({RELEASES}/tag/{tag})"
    return text[:start.start()] + title + section + text[end:]


if __name__ == "__main__":
    updates = {path: render_readme(path.read_text(encoding="utf-8"), sys.argv[1]) for path in READMES}
    for path, content in updates.items():
        if path.read_text(encoding="utf-8") != content:
            path.write_text(content, encoding="utf-8")

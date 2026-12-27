import re
import unittest
import xml.etree.ElementTree as ET
from contextlib import redirect_stdout
from html import unescape
from io import StringIO
from zipfile import ZipFile

from website import DOCS, RELEASES, render as render_page, select_release, summary
from sync_readmes import READMES, render_readme

TEMPLATE = (DOCS / "index.html").read_text(encoding="utf-8")


def render(template, releases):
    return render_page(template, *select_release(releases))


def release(day, **overrides):
    version = f"1.0.{day}"
    names = [f"AxisFrame-{version}-{suffix}" for suffix in (
        "macOS-arm64.dmg", "macOS-arm64.pkg", "Windows-x64-Setup.exe", "Windows-x64-Portable.zip"
    )] + ["SHA256SUMS.txt"]
    return {
        "tag_name": f"v{version}", "published_at": f"2026-01-{day:02d}T16:15:00Z",
        "draft": False, "prerelease": False, "name": f"AxisFrame 2.0 · {version} · 新功能",
        "body": f"## {version} 新增对齐\n\n- 其他内容",
        "assets": [{"name": name, "state": "uploaded", "size": 10,
                    "browser_download_url": f"{RELEASES}/download/v{version}/{name}"} for name in names],
        **overrides,
    }


class WebsiteTests(unittest.TestCase):
    def test_live_template(self):
        newest = release(4)
        page = render(TEMPLATE, [release(1), release(3), newest, release(2),
                                release(5, draft=True), release(6, prerelease=True)])
        self.assertIn("<!--version-->1.0.4 ", page)
        self.assertEqual(page.count("/releases/download/"), 5)
        for asset in newest["assets"]:
            self.assertIn(f'href="{asset["browser_download_url"]}"', page)
        self.assertIn('/tag/v1.0.4">官方发布页', page)
        self.assertEqual(page.count(f'<li><a href="{RELEASES}'), 3)
        self.assertLess(page.index('v1.0.4"><strong>'), page.index('v1.0.3"><strong>'))
        self.assertIn('datetime="2026-01-05"', page)
        self.assertIn("新增对齐</span>", page)
        self.assertIn("从 0.8.17 起", page)

    def test_incomplete_keeps_previous_site(self):
        old = release(1)
        for i in range(5):
            new = release(2)
            new["assets"].pop(i)
            with redirect_stdout(StringIO()) as log:
                self.assertEqual(render(TEMPLATE, [new, old]), render(TEMPLATE, [old]))
            self.assertIn("::warning::Skipping v1.0.2", log.getvalue())

    def test_invalid_or_empty_catalog_stops_deployment(self):
        with self.assertRaises(ValueError):
            render(TEMPLATE, [])
        for change in ({"size": 0}, {"state": "starter"}, {"browser_download_url": "https://example.org"}):
            new = release(2)
            new["assets"][0].update(change)
            with redirect_stdout(StringIO()), self.assertRaises(ValueError):
                render(TEMPLATE, [new])

    def test_summary_and_html_escaping(self):
        self.assertEqual(summary(release(1, body="")), "新功能")
        self.assertEqual(summary(release(1, body="## 1.0.1\n- **自动吸附**。更多。")), "自动吸附。")
        self.assertLessEqual(len(summary(release(1, body="长" * 100))), 38)
        page = render(TEMPLATE, [release(1, body="<script>alert(1)</script>")])
        self.assertIn("&lt;script&gt;", page)
        self.assertNotIn("<script>alert", page)

    def test_mirrors_are_independent_and_optional(self):
        history, links = select_release([release(1)])
        settings = {"BAIDU_SHARE_URL": "https://pan.baidu.com/s/example?pwd=1234",
                    "BAIDU_SHARE_CODE": "1234"}
        self.assertNotIn("网盘目录", render_page(TEMPLATE, history, links))
        page = render_page(TEMPLATE, history, links, settings)
        self.assertIn("提取码 1234", page)
        self.assertNotIn("夸克网盘", page)
        settings["QUARK_SHARE_URL"] = "https://pan.quark.cn/s/example"
        page = render_page(TEMPLATE, history, links, settings)
        self.assertIn("百度网盘", page)
        self.assertIn("夸克网盘", page)
        settings["BAIDU_SHARE_URL"] = "https://pan.baidu.com.example.org/s/example"
        with redirect_stdout(StringIO()):
            page = render_page(TEMPLATE, history, links, settings)
        self.assertNotIn("百度网盘", page)
        self.assertIn("夸克网盘", page)

    def test_missing_template_marker_stops_deployment(self):
        with self.assertRaises(ValueError):
            render(TEMPLATE.replace("data-history", ""), [release(1)])


class ProjectLinkTests(unittest.TestCase):
    def test_summary_skips_linked_copy(self):
        for text in ("[Offer](https://shop.example/item)", "www.shop.example", "//shop.example"):
            self.assertEqual(summary(release(1, body=text + "\n调整孔位")), "调整孔位")

    def test_public_links_stay_with_the_project(self):
        project = re.compile(
            r"https://(?:github\.com/HansonChan/AxisFrame(?:/[^\s]*)?"
            r"|hansonchan\.github\.io/AxisFrame/[^\s]*"
            r"|pan\.(?:baidu\.com|quark\.cn)/s/[\w-]+(?:\?pwd=\w+)?)"
        )
        for path in [*READMES, *DOCS.rglob("*")]:
            if path.suffix not in {".md", ".html", ".css", ".js"}:
                continue
            for url in links_in(path.read_text(encoding="utf-8")):
                self.assertIsNotNone(project.fullmatch(url), f"{path}: {url}")

    def test_client_links_are_only_for_updates(self):
        root = DOCS.parent
        paths = [*root.glob("src/**/*.rs"), *root.glob("assets/**/*.json"),
                 *root.glob("assets/**/*.axisframe"), *root.glob("examples/**/*.axisframe"),
                 *DOCS.glob("*.axisframe")]
        for path in paths:
            text = path.read_text(encoding="utf-8")
            allowed = set()
            if path == root / "src/mcp/ui.rs":
                allowed = {"http://127.0.0.1:8765/mcp", "http://127.0.0.1:8765/pair"}
            if path == root / "src/updates.rs":
                # The unit tests intentionally supply invalid URLs.
                text = text.partition("#[cfg(test)]\nmod tests {")[0]
                allowed = {"https://github.com", RELEASES + "/latest",
                           "https://api.github.com/repos/HansonChan/AxisFrame/releases/latest"}
            self.assertEqual(set(links_in(text)) - allowed, set(), str(path))

    def test_sample_workbooks_have_no_external_relationships(self):
        for path in DOCS.glob("*.xlsx"):
            with ZipFile(path) as workbook:
                for name in workbook.namelist():
                    if name.endswith(".rels"):
                        for rel in ET.fromstring(workbook.read(name)):
                            self.assertNotEqual(rel.get("TargetMode"), "External", name)


def links_in(text):
    return re.findall(r"""(?:https?://|(?<![:/])//(?=[\w.-]+\.)|www\.)[^\s"'<>\)\]]+""",
                      unescape(text), re.I)


class ReadmeTests(unittest.TestCase):
    def test_both_languages_share_site_version_and_downloads(self):
        newest = release(3)
        incomplete = release(4, assets=[])
        with redirect_stdout(StringIO()):
            history, links = select_release([incomplete, release(5, prerelease=True), newest])
        page = render_page(TEMPLATE, history, links)
        tag = history[0]["tag_name"]
        for path in READMES:
            original = path.read_text(encoding="utf-8")
            result = render_readme(original, tag)
            self.assertIn(f"[1.0.3]({RELEASES}/tag/v1.0.3)", result)
            for asset in newest["assets"]:
                url = asset["browser_download_url"]
                self.assertIn(url, page)
                self.assertEqual(result.count(f"]({url})"), 1)
            self.assertEqual(original.split("\n## ")[2:], result.split("\n## ")[2:])
            self.assertEqual(render_readme(result, tag), result)
            self.assertEqual(render_readme(result, "v1.0.6"), render_readme(original, "v1.0.6"))

    def test_reject_missing_or_duplicate_link_and_invalid_tag(self):
        text = READMES[0].read_text(encoding="utf-8")
        for changed in [text.replace(".dmg)", ".zip)"), text.replace(".zip)", ".exe)")]:
            with self.assertRaises(ValueError):
                render_readme(changed, "v1.0.4")
        with self.assertRaises(ValueError):
            render_readme(text, "v1.0.4-beta")


if __name__ == "__main__":
    unittest.main()

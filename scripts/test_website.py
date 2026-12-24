import unittest
from contextlib import redirect_stdout
from io import StringIO

from website import DOCS, RELEASES, render, summary

TEMPLATE = (DOCS / "index.html").read_text(encoding="utf-8")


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

    def test_missing_template_marker_stops_deployment(self):
        with self.assertRaises(ValueError):
            render(TEMPLATE.replace("data-history", ""), [release(1)])


if __name__ == "__main__":
    unittest.main()

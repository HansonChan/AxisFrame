"""Launched only by the isolated Metal test. The test key lives in memory."""
import asyncio
import base64
import json
import secrets
import sys
from pathlib import Path

try:
    import httpx2 as httpx
except ImportError:
    import httpx
from mcp import ClientSession
from mcp.client.streamable_http import streamable_http_client


async def main():
    host, folder = sys.argv[1:]
    assert host.startswith("127.0.0.1:") and host != "127.0.0.1:8765"
    root = Path(folder)
    url = "http://" + host
    key = secrets.token_hex(32)
    headers = {"Authorization": "Bearer " + key}

    async def sync(send, wait):
        (root / send).touch()
        for _ in range(200):
            if (root / wait).exists():
                return
            await asyncio.sleep(.05)
        raise TimeoutError(wait)

    async with httpx.AsyncClient(trust_env=False, timeout=12) as client:
        async def request(path="/mcp", extra=None, data=None):
            return await client.post(url + path, headers=headers | (extra or {}), json=data or {})

        assert (await request()).status_code == 401
        assert (await request(extra={"Origin": "null"})).status_code == 403
        assert (await request(extra={"Host": "localhost"})).status_code == 403
        payload = {"name": "Metal QA"}
        result = (await request("/pair", data=payload)).json()
        assert result["status"] == "pending"
        assert (await request()).status_code == 401
        (root / "code").write_text(result["code"])
        for _ in range(100):
            if (await request("/pair", data=payload)).json()["status"] == "paired":
                break
            await asyncio.sleep(.1)
        else:
            raise TimeoutError("pairing")
        assert key not in (root / "MCP.json").read_text()
        print("PASS origin, host, unauthorized, pairing code, approval, hash-only persistence")
        await asyncio.sleep(.4)
        used = set()
        for pass_no in range(2):
            async with httpx.AsyncClient(headers=headers, trust_env=False, timeout=15) as http:
                async with streamable_http_client(url + "/mcp", http_client=http) as (r, w, *_):
                    async with ClientSession(r, w) as session:
                        init = await session.initialize()
                        assert init.server_info.name == "AxisFrame"
                        names = {t.name for t in (await session.list_tools()).tools}
                        print("MCP", init.protocol_version, len(names), "tools")

                        async def call(tool, fail=False, **kwargs):
                            used.add(tool)
                            reply = await session.call_tool(tool, kwargs)
                            assert bool(reply.is_error) == fail, (tool, kwargs, reply.content[0].text[:250])
                            if fail:
                                print("REJECT", tool, reply.content[0].text[:100])
                                return
                            if tool == "screenshot":
                                png = base64.b64decode(reply.content[1].data)
                                assert png.startswith(b"\x89PNG") and len(png) > 5000
                                (Path("qa/mcp-service") / "canvas.png").write_bytes(png)
                            return json.loads(reply.content[0].text)

                        if pass_no:
                            assert (await call("get_scene"))["parts"]
                            await call("history", action="restore", checkpoint=checkpoint)
                            assert len((await call("get_scene"))["parts"]) == 2
                            print("PASS reconnect, restore after service restart")
                            break
                        await call("project", action="new", name="Smoke")
                        assert (await call("get_catalog", query="shaft"))["catalog"]
                        shaft = {"sku": "SHAFT-10-500"}
                        steps = [{"tool": "add_parts", "arguments": {"parts": [shaft, dict(shaft, position=[100, 0, 0])]}},
                                 {"tool": "transform", "arguments": {"delta": [10, 0, 0]}}]
                        await call("transaction", True, action="apply", steps=steps + [{"tool": "transform", "arguments": {"ids": [999]}}])
                        assert not (await call("get_scene"))["parts"]
                        for action in ["rollback", "commit"]:
                            temp = await call("transaction", action="preview", steps=steps)
                            assert not (await call("get_scene"))["parts"]
                            await call("transaction", action=action, preview_id=temp["preview_id"])
                        assert (await call("history", action="list"))["undo"] == 1
                        await sync("undo", "undone")
                        await call("history", action="redo")
                        assert len((await call("get_scene"))["parts"]) == 2
                        await call("history", action="undo")
                        await call("history", action="redo")
                        print("PASS atomic failure, preview, rollback, commit, local Cmd-Z, MCP undo & redo")
                        await call("select", ids=[1, 2])
                        assert len((await call("get_selection"))["parts"]) == 2
                        m = await call("measure")
                        assert abs(m["gaps"][0]-90) < .1 and m["angle"] < .01, m
                        await call("transform", True, ids=[1], delta=[1, 0, 0], expected_revision=0)
                        checkpoint = (await call("edit_parts", ids=[1], length=450, material="matteBlack"))["checkpoint"]
                        await call("align", action="shafts", ids=[1, 2])
                        await call("group", action="join", name="pair", ids=[1, 2])
                        await call("transform", ids=[1], degrees=45, axis="z")
                        await call("group", action="ungroup")
                        await call("history", action="restore", checkpoint=checkpoint)
                        await call("resize", ids=[1, 2], size=[150, 600, 10])
                        await call("array", ids=[1], counts=[1, 2], step=[0, 200])
                        await call("drill", True, action="add", ids=[1], diameter=10, at=[0, 0])
                        p = await call("add_parts", parts=[{"sku": "PANEL-001", "length": 500, "width": 300, "thickness": 18, "material": "acrylic"}])
                        board = p["selection"][0]
                        await call("drill", action="corners", ids=[board], at=[25, 25], diameter=10)
                        await call("drill", action="from_shafts", ids=[board], shafts=[1], clearance=.2)
                        await call("inspect")
                        await call("connect", ids=[board], action="disconnect")
                        await call("camera", view="fit")
                        await call("display", grid=False, labels=True, wireframe=True)
                        print("PASS select, measure, edit, align, group, rotate, resize, array, drill, connect, inspect, camera, display")
                        await call("project", action="save_as", name="Smoke")
                        source = root / "Projects" / "Smoke.axisframe"
                        original = source.read_bytes()
                        await call("transform", ids=[board], delta=[0, 10, 0])
                        assert source.read_bytes() == original
                        for fmt in ["xlsx", "csv", "glb", "png", "axisframe"]:
                            file = await call("export", name="Test", format=fmt)
                            assert (root / file["file"]).stat().st_size > 50
                        await call("export", True, name="../Escape", format="csv")
                        (root / "deny").touch()
                        await call("project", True, action="save_as", name="Smoke")
                        (root / "deny").unlink()
                        assert source.read_bytes() == original
                        await call("export", True, name="Test", format="csv")
                        (root / "shot").touch()
                        await call("screenshot")
                        (root / "shot").unlink()
                        print("PASS source preserved, exports, denial, screenshot encoding with Metal frame")
                        await call("project", action="open", name="Smoke")
                        await call("project", action="new", template="two-tier")
                        assert len((await call("get_scene"))["parts"]) > 4
                        await call("project", action="new", name="Connector")
                        await call("add_parts", parts=[shaft, {"sku":"EQUAL-CROSS-10-10","position":[7.5,0,0]}])
                        await call("connect", ids=[2], action="solve", targets=[1])
                        before = await call("get_scene", ports=True)
                        assert len(before["links"]) == 1
                        await call("transform", ids=[2], degrees=22.5, axis="shaft")
                        after = await call("get_scene", ports=True)
                        assert before["parts"][0] == after["parts"][0]
                        assert before["links"] == after["links"]
                        assert before["parts"][1]["rotation"] != after["parts"][1]["rotation"]
                        await call("edit_parts", True, ids=[2], length=200)
                        await call("transform", True, ids=[2], delta=[200,0,0])
                        await call("connect", ids=[2], action="disconnect", link=after["links"][0])
                        await call("edit_parts", ids=[1], locked=True)
                        await call("edit_parts", True, ids=[1], action="delete")
                        await call("edit_parts", ids=[1], locked=False)
                        await call("edit_parts", ids=[1], action="mirror", axis="z")
                        await call("edit_parts", ids=[3], action="delete")
                        await call("edit_parts", ids=[1], action="copy", delta=[100,0,0])
                        await call("align", ids=[1,3], axis="y", action="min")
                        await call("transform", ids=[3], rotation=[0,0,45])
                        assert abs((await call("measure", ids=[1,3]))["angle"]-45)<.01
                        print("PASS connected shaft turn, fixed connector, lock, mirror, delete, copy, angle")
                        assert used == names, names-used
            await sync("restart", "ready")
        await sync("revoke", "revoked")
        assert (await request()).status_code == 401
        print("PASS revoke, all", len(used), "tools")


if __name__ == "__main__":
    asyncio.run(main())

#!/usr/bin/env python3
"""Create or reuse a GitCode Release and upload built assets.

Environment variables:
  GITCODE_TOKEN      required, GitCode user access token
  TAG                required, release tag name
  COMMIT_SHA         optional, target_commitish when creating a missing tag
  RELEASE_NAME       required
  RELEASE_BODY       optional
  RELEASE_STATUS     optional, pre|latest
  GITCODE_REPO_URL   optional, defaults to the Mistaka mirror
  GITCODE_API_BASE   optional, defaults to https://api.gitcode.com
  ASSETS_DIR         optional, defaults to release-assets
"""

from __future__ import annotations

import json
import mimetypes
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

ASSET_SUFFIXES = {
    ".apk", ".appimage", ".deb", ".dmg", ".exe", ".msi", ".rpm", ".tar.gz", ".zip",
}
RETRYABLE = {429, 502, 503}


class GitCodeError(RuntimeError):
    pass


def env(name: str, default: str = "") -> str:
    return os.environ.get(name, default).strip()


def parse_repo(url: str) -> tuple[str, str]:
    value = url.strip().rstrip("/")
    if value.startswith("git@"):
        value = value.split(":", 1)[1]
    value = re.sub(r"^https?://[^/]+/", "", value)
    if value.endswith(".git"):
        value = value[:-4]
    parts = value.split("/")
    if len(parts) < 2:
        raise GitCodeError(f"无法从 GITCODE_REPO_URL 解析 owner/repo: {url}")
    return parts[0], parts[1]


def q(value: str) -> str:
    return urllib.parse.quote(value, safe="")


class Client:
    def __init__(self, base: str, token: str):
        self.base = base.rstrip("/")
        self.token = token

    def url(self, path: str, **params: str) -> str:
        query = {"access_token": self.token, **params}
        return f"{self.base}{path}?{urllib.parse.urlencode(query)}"

    def safe_url(self, url: str) -> str:
        return url.replace(self.token, "***")

    def request(
        self,
        method: str,
        path: str,
        *,
        body: bytes | None = None,
        headers: dict[str, str] | None = None,
        params: dict[str, str] | None = None,
        allow_404: bool = False,
    ) -> tuple[int, bytes]:
        url = self.url(path, **(params or {}))
        request_headers = {"Accept": "application/json", "User-Agent": "mistaka-ci/1.0"}
        if body is not None:
            request_headers["Content-Type"] = "application/json"
        if headers:
            request_headers.update(headers)
        req = urllib.request.Request(url, data=body, headers=request_headers, method=method)
        for attempt in range(4):
            try:
                with urllib.request.urlopen(req, timeout=60) as response:
                    return response.status, response.read()
            except urllib.error.HTTPError as exc:
                detail = exc.read().decode("utf-8", errors="replace")[:1000]
                if allow_404 and exc.code == 404:
                    return 404, b""
                if exc.code in RETRYABLE and attempt < 3:
                    time.sleep(2 ** attempt)
                    continue
                raise GitCodeError(
                    f"{method} {self.safe_url(url)} failed: HTTP {exc.code} {detail}"
                ) from None
            except urllib.error.URLError as exc:
                if attempt < 3:
                    time.sleep(2 ** attempt)
                    continue
                raise GitCodeError(f"{method} {self.safe_url(url)} failed: {exc.reason}") from None
        raise GitCodeError(f"{method} {self.safe_url(url)} failed after retries")

    def json_request(self, method: str, path: str, **kwargs: object) -> dict:
        body = kwargs.pop("json_body", None)
        payload = json.dumps(body).encode("utf-8") if body is not None else None
        _, data = self.request(method, path, body=payload, **kwargs)
        if not data:
            return {}
        try:
            result = json.loads(data)
        except json.JSONDecodeError as exc:
            raise GitCodeError(f"{path} 返回的不是 JSON: {data[:200]!r}") from exc
        if not isinstance(result, dict):
            raise GitCodeError(f"{path} 返回了非对象 JSON")
        return result


def find_assets(assets_dir: pathlib.Path) -> list[pathlib.Path]:
    if not assets_dir.is_dir():
        raise GitCodeError(f"产物目录不存在: {assets_dir}")
    found: list[pathlib.Path] = []
    for path in sorted(assets_dir.rglob("*")):
        if not path.is_file():
            continue
        name = path.name.lower()
        if any(name.endswith(suffix) for suffix in ASSET_SUFFIXES):
            found.append(path)
    return found


def main() -> int:
    token = env("GITCODE_TOKEN")
    tag = env("TAG")
    name = env("RELEASE_NAME")
    if not token or not tag or not name:
        raise GitCodeError("缺少 GITCODE_TOKEN / TAG / RELEASE_NAME")

    repo_url = env("GITCODE_REPO_URL", "https://gitcode.com/gcw_NQzkwjK0/drafftink-mistakes.git")
    api_base = env("GITCODE_API_BASE", "https://api.gitcode.com")
    owner, repo = parse_repo(repo_url)
    base = f"/api/v5/repos/{q(owner)}/{q(repo)}"
    client = Client(api_base, token)

    release_path = f"{base}/releases/tags/{q(tag)}"
    try:
        release = client.json_request("GET", release_path, allow_404=True)
    except GitCodeError as exc:
        if "HTTP 404" not in str(exc):
            raise
        release = {}
    if release:
        print(f"GitCode release already exists: {tag}")
    else:
        body_text = env("RELEASE_BODY", name)
        payload = {
            "tag_name": tag,
            "name": name,
            "body": body_text,
            "release_status": "pre" if env("RELEASE_STATUS", "nightly") == "nightly" else "latest",
        }
        if env("COMMIT_SHA"):
            payload["target_commitish"] = env("COMMIT_SHA")
        release = client.json_request("POST", f"{base}/releases", json_body=payload)
        print(f"Created GitCode release: {tag}")

    existing = {
        asset.get("name")
        for asset in release.get("assets", [])
        if isinstance(asset, dict) and asset.get("name")
    }
    assets = find_assets(pathlib.Path(env("ASSETS_DIR", "release-assets")))
    if not assets:
        raise GitCodeError("没有找到可上传的发布产物")

    for path in assets:
        filename = path.name
        if filename in existing:
            print(f"skip existing asset: {filename}")
            continue
        info = client.json_request(
            "GET",
            f"{base}/releases/{q(tag)}/upload_url",
            params={"file_name": filename},
        )
        upload_url = info.get("url")
        if not upload_url:
            raise GitCodeError(f"{filename}: upload_url 响应缺少 url")
        headers = info.get("headers") or {}
        if not isinstance(headers, dict):
            raise GitCodeError(f"{filename}: upload_url 响应 headers 格式错误")
        headers = {str(k): str(v) for k, v in headers.items()}
        headers.setdefault("Content-Type", mimetypes.guess_type(filename)[0] or "application/octet-stream")
        # upload_url 是服务端返回的预签名地址，不再追加 access_token。
        # 大文件上传在 CI 网络上偶发 write timeout / 5xx，重试 3 次（每次重建 Request，
        # urllib 的 Request 对象在一次失败后不能复用），超时递增 180/240/300s。
        last_error: Exception | None = None
        for attempt in range(3):
            upload_req = urllib.request.Request(
                upload_url, data=path.read_bytes(), headers=headers, method="PUT"
            )
            try:
                with urllib.request.urlopen(upload_req, timeout=180 + 60 * attempt) as response:
                    response.read()
                break
            except urllib.error.HTTPError as exc:
                detail = exc.read().decode("utf-8", errors="replace")[:500]
                last_error = GitCodeError(
                    f"upload {filename} failed: HTTP {exc.code} {detail}"
                )
                if exc.code not in RETRYABLE or attempt == 2:
                    raise last_error from None
            except urllib.error.URLError as exc:
                last_error = GitCodeError(f"upload {filename} failed: {exc.reason}")
                if attempt == 2:
                    raise last_error from None
            time.sleep(2 ** attempt)
        print(f"uploaded {filename} ({path.stat().st_size} bytes)")

    print(f"GitCode release ready: https://gitcode.com/{owner}/{repo}/releases/tag/{q(tag)}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except GitCodeError as exc:
        print(f"::error::{exc}", file=sys.stderr)
        raise SystemExit(1)

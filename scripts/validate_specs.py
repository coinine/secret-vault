#!/usr/bin/env python3
"""Validate openapi.yaml and openapi.zh-CN.yaml refs, parity, and site/assets sync."""

from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

import yaml

ROOT = Path(__file__).resolve().parent.parent
HTTP_METHODS = ("get", "post", "put", "delete", "patch")


def collect_refs(node: Any, out: list[str]) -> None:
    if isinstance(node, dict):
        if "$ref" in node and isinstance(node["$ref"], str):
            out.append(node["$ref"])
        for v in node.values():
            collect_refs(v, out)
    elif isinstance(node, list):
        for v in node:
            collect_refs(v, out)


def resolve_ref(spec: dict[str, Any], ref: str) -> None:
    if not ref.startswith("#/"):
        raise ValueError(f"Non-local $ref not allowed: {ref}")
    cur: Any = spec
    for part in ref[2:].split("/"):
        if part not in cur:
            raise KeyError(f"Unresolved $ref: {ref}")
        cur = cur[part]


def op_keys(spec: dict[str, Any]) -> set[tuple[str, str]]:
    keys = set()
    for path, item in spec.get("paths", {}).items():
        for m in HTTP_METHODS:
            if m in item:
                keys.add((m.upper(), path))
    return keys


def main() -> None:
    en_path = ROOT / "openapi.yaml"
    zh_path = ROOT / "openapi.zh-CN.yaml"
    en = yaml.safe_load(en_path.read_text(encoding="utf-8"))
    zh = yaml.safe_load(zh_path.read_text(encoding="utf-8"))

    for label, spec in (("openapi.yaml", en), ("openapi.zh-CN.yaml", zh)):
        refs: list[str] = []
        collect_refs(spec, refs)
        for r in refs:
            resolve_ref(spec, r)
        ops = op_keys(spec)
        print(f"OK {label}: {len(spec['paths'])} paths, {len(ops)} ops, {len(refs)} $refs valid")

    en_ops, zh_ops = op_keys(en), op_keys(zh)
    if en_ops != zh_ops:
        print(f"ERROR parity mismatch! en-zh={en_ops - zh_ops}, zh-en={zh_ops - en_ops}", file=sys.stderr)
        sys.exit(1)

    en_schemas = set(en.get("components", {}).get("schemas", {}).keys())
    zh_schemas = set(zh.get("components", {}).get("schemas", {}).keys())
    if en_schemas != zh_schemas:
        print(f"ERROR schema mismatch! en-zh={en_schemas - zh_schemas}, zh-en={zh_schemas - en_schemas}", file=sys.stderr)
        sys.exit(1)

    data_js = ROOT / "site" / "assets" / "openapi-data.js"
    if data_js.exists():
        raw = data_js.read_text(encoding="utf-8")
        json_str = raw.split("window.OPENAPI_DATA = ", 1)[1].rstrip().rstrip(";")
        parsed = json.loads(json_str)
        assert len(parsed["en"]["operations"]) == len(en_ops)
        assert len(parsed["zh"]["operations"]) == len(zh_ops)
        print(f"OK site/assets/openapi-data.js matches ({len(en_ops)} ops each)")

    # Check raw copies match
    for fname in ("openapi.yaml", "openapi.zh-CN.yaml", "AI_PROMPT.md", "AI_PROMPT.zh-CN.md"):
        site_copy = ROOT / "site" / fname
        if site_copy.exists() and site_copy.read_bytes() != (ROOT / fname).read_bytes():
            print(f"ERROR site/{fname} is out of sync with {fname}", file=sys.stderr)
            sys.exit(1)

    print("All OpenAPI and site sync checks passed.")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Generate site/assets/openapi-data.js and copy raw specs/prompts into site/."""

from __future__ import annotations

import json
import shutil
from pathlib import Path
from typing import Any

import yaml

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
HTTP_METHODS = ("get", "post", "put", "delete", "patch")


def resolve_ref(spec: dict[str, Any], ref: str) -> dict[str, Any]:
    cur: Any = spec
    for part in ref.lstrip("#/").split("/"):
        cur = cur[part]
    return cur


def extract_operations(spec: dict[str, Any]) -> dict[str, Any]:
    ops = []
    for path, item in spec.get("paths", {}).items():
        path_params = [
            resolve_ref(spec, p["$ref"]) if "$ref" in p else p
            for p in item.get("parameters", [])
        ]
        for method in HTTP_METHODS:
            if method not in item:
                continue
            op = item[method]
            params = []
            seen = set()
            for raw_p in path_params + op.get("parameters", []):
                p = resolve_ref(spec, raw_p["$ref"]) if "$ref" in raw_p else raw_p
                key = (p.get("in"), p.get("name"))
                if key in seen:
                    continue
                seen.add(key)
                schema = p.get("schema", {})
                if "$ref" in schema:
                    schema = resolve_ref(spec, schema["$ref"])
                params.append(
                    {
                        "name": p.get("name", ""),
                        "in": p.get("in", ""),
                        "required": bool(p.get("required", False)),
                        "description": p.get("description", ""),
                        "type": (
                            ", ".join(schema["type"])
                            if isinstance(schema.get("type"), list)
                            else schema.get("type", "string")
                        ),
                        "default": schema.get("default"),
                        "enum": schema.get("enum"),
                    }
                )

            req_example = None
            rb = op.get("requestBody", {})
            json_ct = rb.get("content", {}).get("application/json", {})
            if "example" in json_ct:
                req_example = json_ct["example"]
            elif "examples" in json_ct:
                first = next(iter(json_ct["examples"].values()))
                req_example = first.get("value")

            responses = []
            for code, raw_r in op.get("responses", {}).items():
                r = resolve_ref(spec, raw_r["$ref"]) if "$ref" in raw_r else raw_r
                responses.append({"code": str(code), "description": r.get("description", "")})

            ops.append(
                {
                    "id": op.get("operationId", f"{method}_{path}"),
                    "method": method.upper(),
                    "path": path,
                    "tag": (op.get("tags") or ["General"])[0],
                    "summary": op.get("summary", ""),
                    "description": op.get("description", "").strip(),
                    "authOptional": op.get("security") == [],
                    "parameters": params,
                    "requestExample": req_example,
                    "responses": responses,
                }
            )
    return {
        "title": spec.get("info", {}).get("title", ""),
        "version": spec.get("info", {}).get("version", ""),
        "server": (spec.get("servers") or [{"url": "http://127.0.0.1:4789"}])[0]["url"],
        "tags": [t["name"] for t in spec.get("tags", [])],
        "operations": ops,
    }


def main() -> None:
    en = yaml.safe_load((ROOT / "openapi.yaml").read_text(encoding="utf-8"))
    zh = yaml.safe_load((ROOT / "openapi.zh-CN.yaml").read_text(encoding="utf-8"))

    payload = {
        "en": extract_operations(en),
        "zh": extract_operations(zh),
    }

    (SITE / "assets").mkdir(parents=True, exist_ok=True)
    out = SITE / "assets" / "openapi-data.js"
    out.write_text(
        "// Auto-generated from openapi.yaml and openapi.zh-CN.yaml via scripts/build_site_data.py\n"
        f"window.OPENAPI_DATA = {json.dumps(payload, ensure_ascii=False, indent=2)};\n",
        encoding="utf-8",
    )

    for fname in ("openapi.yaml", "openapi.zh-CN.yaml", "AI_PROMPT.md", "AI_PROMPT.zh-CN.md"):
        shutil.copy2(ROOT / fname, SITE / fname)

    print(
        f"Generated {out.relative_to(ROOT)} "
        f"(en: {len(payload['en']['operations'])} ops, zh: {len(payload['zh']['operations'])} ops)"
    )


if __name__ == "__main__":
    main()

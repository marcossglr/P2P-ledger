#!/usr/bin/env python3
"""Verify that NPM (@tauri-apps/*) and Rust (tauri / tauri-plugin-*) major.minor versions match."""

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PACKAGE_JSON = ROOT / "package.json"
PACKAGE_LOCK = ROOT / "package-lock.json"
CARGO_LOCK = ROOT / "src-tauri" / "Cargo.lock"


def major_minor(version: str) -> tuple[str, str]:
    parts = version.strip().split(".")
    return (parts[0], parts[1]) if len(parts) >= 2 else (version, "0")


def cargo_version(lock_text: str, crate_name: str) -> str | None:
    match = re.search(
        rf'name = "{re.escape(crate_name)}"\r?\nversion = "([^"]+)"',
        lock_text,
    )
    return match.group(1) if match else None


def main() -> int:
    pkg = json.loads(PACKAGE_JSON.read_text(encoding="utf-8"))
    pkg_lock = json.loads(PACKAGE_LOCK.read_text(encoding="utf-8")).get("packages", {})
    cargo_lock = CARGO_LOCK.read_text(encoding="utf-8")

    deps = {}
    deps.update(pkg.get("dependencies", {}))
    deps.update(pkg.get("devDependencies", {}))

    pairs: list[tuple[str, str]] = []
    if "@tauri-apps/api" in deps:
        pairs.append(("tauri", "@tauri-apps/api"))

    for npm_name in sorted(deps):
        if npm_name.startswith("@tauri-apps/plugin-"):
            plugin_suffix = npm_name.removeprefix("@tauri-apps/plugin-")
            pairs.append((f"tauri-plugin-{plugin_suffix}", npm_name))

    mismatches: list[str] = []
    for crate_name, npm_name in pairs:
        rust_ver = cargo_version(cargo_lock, crate_name)
        npm_ver = pkg_lock.get(f"node_modules/{npm_name}", {}).get("version")

        if not rust_ver or not npm_ver:
            mismatches.append(
                f"  - {crate_name} ({rust_ver or 'no encontrado'}) <-> {npm_name} ({npm_ver or 'no encontrado'})"
            )
            continue

        if major_minor(rust_ver) != major_minor(npm_ver):
            mismatches.append(
                f"  - {crate_name} (v{rust_ver}) != {npm_name} (v{npm_ver})"
            )
        else:
            print(f"OK  {crate_name:24} Rust={rust_ver:10} NPM={npm_ver}")

    if mismatches:
        print("\nERROR: Desalineación de versiones Tauri entre Rust (Cargo.lock) y NPM (package-lock.json):", file=sys.stderr)
        print("\n".join(mismatches), file=sys.stderr)
        print("\nActualiza ambos ecosistemas juntos antes de hacer merge o release.", file=sys.stderr)
        return 1

    print("\nParidad de versiones Tauri verificada correctamente.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""Bootstrap & downstream sync utility for mcp-setup-rs (SSOT).

Commands (long + 1-letter aliases):
  check (c)   Run cargo fmt --check and cargo clippy --all-targets -- -D warnings
  test  (t)   Run cargo test
  sync  (sy)  Re-vendor mcp-setup-rs into crates.io-published repos and update git-dep consumers
"""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
CGLIBS = ROOT.parent
CGPROJS = CGLIBS.parent / "cgprojs"

VENDORED_TARGETS: list[tuple[Path, str | None]] = [
    (CGLIBS / "filesystem-mcp-rs" / "src" / "mcp_setup", None),
    (CGLIBS / "blender-mcp-rs" / "src" / "mcp_setup", None),
    (CGLIBS / "flow-mcp-rs" / "src" / "mcp_setup", "flow_mcp"),
]

GIT_DEP_TARGETS: list[Path] = [
    CGLIBS / "computer-mcp-rs",
    CGLIBS / "gitnexus-rs",
    CGLIBS / "google-mcp-rs",
    CGPROJS / "oh-my-harness",
    CGPROJS / "shopify-mcp-rs",
]

VENDOR_DOC_SECTION = """//!
//! # Vendored copy — do not edit here
//!
//! This module is a verbatim copy of the private `mcp-setup-rs` crate (see `VENDOR.md` for the
//! pinned commit and the resync procedure). It is vendored rather than consumed as a git
//! dependency because crates.io rejects git dependencies: every dependency of a published crate
//! must itself exist on crates.io, and `mcp-setup-rs` is deliberately private. Fixes belong
//! upstream, in the private repo; re-vendor from there.
//!
//! The only edit applied to the upstream sources is mechanical: `crate::` → `crate::mcp_setup::`,
//! because the vendored files address what was their own crate root and is now this module. The
//! upstream `cli` cargo feature is dropped — this host always builds the CLI."""


def run_cmd(cmd: list[str], cwd: Path = ROOT) -> int:
    print(f"[mcp-setup-rs] ({cwd.name}) $ {' '.join(cmd)}")
    proc = subprocess.run(cmd, cwd=cwd)
    return proc.returncode


def git_head_info() -> tuple[str, str]:
    sha = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
    ).strip()
    subj = subprocess.check_output(
        ["git", "log", "-1", "--format=%s"], cwd=ROOT, text=True
    ).strip()
    return sha, subj


def transform_mod_rs(raw: str, doctest_crate: str | None) -> str:
    text = raw.replace("\r\n", "\n")
    if doctest_crate:
        text = text.replace(
            "//! use mcp_setup::{",
            f"//! use {doctest_crate}::mcp_setup::{{",
        )
    anchor = "//! subcommands with a results table."
    if anchor in text:
        text = text.replace(anchor, anchor + "\n" + VENDOR_DOC_SECTION, 1)
    text = text.replace(
        '#[cfg(feature = "cli")]\npub mod cli;\n',
        "pub mod cli;\n\n#[cfg(test)]\nmod tests;\n",
    )
    return text


def rewrite_crate_paths(path: Path) -> None:
    text = path.read_text(encoding="utf-8").replace("\r\n", "\n")
    text = re.sub(r"\bcrate::(?!mcp_setup::)", "crate::mcp_setup::", text)
    path.write_text(text, encoding="utf-8", newline="\n")


def update_vendor_md(vendor_md: Path, sha: str, subj: str) -> None:
    if not vendor_md.exists():
        return
    text = vendor_md.read_text(encoding="utf-8").replace("\r\n", "\n")
    pattern = re.compile(
        r"(\n    commit  )[0-9a-f]{40}   \([^\n]+(?:\n                                                         [^\n]+)*\)",
        re.MULTILINE,
    )
    replacement = f'\\g<1>{sha}   ("{subj}")'
    new_text = pattern.sub(replacement, text, count=1)
    vendor_md.write_text(new_text, encoding="utf-8", newline="\n")


def sync_vendored_target(dest: Path, doctest_crate: str | None, sha: str, subj: str) -> None:
    if not dest.parent.exists():
        print(f"  [skip] {dest} (parent repo missing)")
        return
    vendor_md_content = None
    vendor_md = dest / "VENDOR.md"
    if vendor_md.exists():
        vendor_md_content = vendor_md.read_text(encoding="utf-8")

    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True, exist_ok=True)

    src_dir = ROOT / "src"
    for item in src_dir.iterdir():
        if item.name == "mcp_setup.rs":
            continue
        target_item = dest / item.name
        if item.is_dir():
            shutil.copytree(item, target_item)
        else:
            shutil.copy2(item, target_item)

    mod_rs = dest / "mod.rs"
    mod_rs.write_text(
        transform_mod_rs((src_dir / "mcp_setup.rs").read_text(encoding="utf-8"), doctest_crate),
        encoding="utf-8",
        newline="\n",
    )

    tests_rs = dest / "tests.rs"
    roundtrip = (ROOT / "tests" / "roundtrip.rs").read_text(encoding="utf-8").replace("\r\n", "\n")
    roundtrip = roundtrip.replace("use mcp_setup::", "use crate::mcp_setup::")
    tests_rs.write_text(roundtrip, encoding="utf-8", newline="\n")

    for rs_file in dest.rglob("*.rs"):
        rewrite_crate_paths(rs_file)

    if vendor_md_content is not None:
        vendor_md.write_text(vendor_md_content, encoding="utf-8", newline="\n")
        update_vendor_md(vendor_md, sha, subj)

    print(f"  [ok] vendored -> {dest} @ {sha[:8]}")


def cmd_check() -> int:
    rc = run_cmd(["cargo", "fmt", "--check"])
    if rc != 0:
        return rc
    return run_cmd(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"])


def cmd_test() -> int:
    return run_cmd(["cargo", "test"])


def cmd_sync(update_git_deps: bool) -> int:
    sha, subj = git_head_info()
    print(f"[mcp-setup-rs] Syncing from HEAD {sha[:12]} ({subj})...")
    for dest, doctest_crate in VENDORED_TARGETS:
        sync_vendored_target(dest, doctest_crate, sha, subj)

    if update_git_deps:
        for repo in GIT_DEP_TARGETS:
            if not (repo / "Cargo.toml").exists():
                continue
            subprocess.run(
                ["cargo", "metadata", "--format-version", "1"],
                cwd=repo,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            rc = run_cmd(["cargo", "update", "-p", "mcp-setup-rs"], cwd=repo)
            if rc != 0:
                print(f"  [warn] cargo update -p mcp-setup-rs failed in {repo.name} (exit {rc})")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        prog="bootstrap.py",
        description="Bootstrap, check, test, and downstream sync for mcp-setup-rs (SSOT).",
    )
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("check", aliases=["c"], help="Run rustfmt check and clippy")
    sub.add_parser("test", aliases=["t"], help="Run unit and integration tests")
    p_sync = sub.add_parser(
        "sync",
        aliases=["sy"],
        help="Re-vendor into crates.io repos and update git-dep consumers",
    )
    p_sync.add_argument(
        "--vendor-only",
        action="store_true",
        help="Only re-vendor inline copies; skip cargo update in git-dep repos",
    )

    args = parser.parse_args()
    if args.cmd in ("check", "c"):
        return cmd_check()
    if args.cmd in ("test", "t"):
        return cmd_test()
    if args.cmd in ("sync", "sy"):
        return cmd_sync(update_git_deps=not args.vendor_only)
    return 1


if __name__ == "__main__":
    sys.exit(main())

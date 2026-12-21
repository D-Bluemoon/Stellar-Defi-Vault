"""PR size labeling, large-PR warning, and contract-logic second-reviewer gate."""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable, Optional

SIZE_LABELS = ("size/xs", "size/s", "size/m", "size/l", "size/xl")
SECOND_REVIEWER_LABEL = "needs-second-reviewer"
WARNING_MARKER = "<!-- pr-size-labeler:warning -->"

# Thresholds (upper bounds exclusive, except size/xl)
SIZE_THRESHOLDS = (
    ("size/xs", 10),
    ("size/s", 50),
    ("size/m", 250),
    ("size/l", 500),
)

# Changed lines in contract-logic Rust files requiring a second approving review.
CONTRACT_SECOND_REVIEWER_THRESHOLD = 100

LOCKFILE_NAMES = frozenset(
    {
        "Cargo.lock",
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "poetry.lock",
        "Pipfile.lock",
        "uv.lock",
        "Gemfile.lock",
        "composer.lock",
    }
)

GENERATED_EXACT_PATHS = frozenset(
    {
        "interface-spec/VaultContract.json",
    }
)

GENERATED_DIR_PREFIXES = (
    "src/snapshots/",
    "test_snapshots/",
    "target/",
    "dist/",
    "build/",
    "node_modules/",
)

GENERATED_SUFFIXES = (
    ".snap",
    ".min.js",
    ".min.css",
)

CONTRACT_LOGIC_PREFIXES = (
    "src/",
    "contracts/",
    "features/",
)


@dataclass(frozen=True)
class PrSizeReport:
    """Computed diff statistics and label decisions for a pull request."""

    total_changed_lines: int
    contract_logic_lines: int
    ignored_files: tuple[str, ...]
    counted_files: tuple[str, ...]
    contract_logic_files: tuple[str, ...]
    size_label: str
    needs_split_warning: bool
    needs_second_reviewer: bool


def is_ignored_file(path: str) -> bool:
    """Return True for lockfiles and generated/snapshot files excluded from sizing."""
    norm = path.lstrip("./").replace("\\", "/")
    name = norm.rsplit("/", 1)[-1]
    if name in LOCKFILE_NAMES:
        return True
    if norm in GENERATED_EXACT_PATHS:
        return True
    if any(norm.startswith(prefix) or f"/{prefix}" in norm for prefix in GENERATED_DIR_PREFIXES):
        return True
    if any(norm.endswith(suffix) for suffix in GENERATED_SUFFIXES):
        return True
    if re.search(r"\.generated\.[^/]+$", name):
        return True
    return False


def is_contract_logic_file(path: str) -> bool:
    """Return True for non-test Rust contract source files."""
    norm = path.lstrip("./").replace("\\", "/")
    if is_ignored_file(norm):
        return False
    if not norm.endswith(".rs"):
        return False
    if not any(norm.startswith(prefix) for prefix in CONTRACT_LOGIC_PREFIXES):
        return False
    if "/tests/" in norm or norm.startswith("tests/") or norm.startswith("fuzz/"):
        return False
    name = norm.rsplit("/", 1)[-1]
    if name == "test.rs" or name.startswith("test_"):
        return False
    return True


def classify_size(changed_lines: int) -> str:
    """Map counted changed lines (additions + deletions) to a size/* label."""
    for label, upper_bound in SIZE_THRESHOLDS:
        if changed_lines < upper_bound:
            return label
    return "size/xl"


def analyze_pr_files(
    files: Iterable[dict],
    contract_threshold: int = CONTRACT_SECOND_REVIEWER_THRESHOLD,
) -> PrSizeReport:
    """Analyze GitHub pull-request file entries and produce sizing & review flags."""
    total_lines = 0
    contract_lines = 0
    ignored: list[str] = []
    counted: list[str] = []
    contract_files: list[str] = []

    for entry in files:
        filename = str(entry.get("filename", ""))
        if not filename:
            continue
        if is_ignored_file(filename):
            ignored.append(filename)
            continue

        changes = entry.get("changes")
        if changes is None:
            changes = int(entry.get("additions", 0)) + int(entry.get("deletions", 0))
        else:
            changes = int(changes)

        counted.append(filename)
        total_lines += changes

        if is_contract_logic_file(filename):
            contract_files.append(filename)
            contract_lines += changes

    size_label = classify_size(total_lines)
    return PrSizeReport(
        total_changed_lines=total_lines,
        contract_logic_lines=contract_lines,
        ignored_files=tuple(ignored),
        counted_files=tuple(counted),
        contract_logic_files=tuple(contract_files),
        size_label=size_label,
        needs_split_warning=(size_label == "size/xl"),
        needs_second_reviewer=(contract_lines >= contract_threshold),
    )


def count_approvals(reviews: Iterable[dict], author_login: str) -> int:
    """Count distinct non-author reviewers whose latest decisive review is APPROVED."""
    latest_by_user: dict[str, str] = {}
    author_cf = author_login.casefold()
    for review in reviews:
        user = (review.get("user") or {}).get("login") or ""
        if not user or user.casefold() == author_cf:
            continue
        state = str(review.get("state", "")).upper()
        if state in {"APPROVED", "CHANGES_REQUESTED", "DISMISSED"}:
            latest_by_user[user.casefold()] = state
    return sum(1 for state in latest_by_user.values() if state == "APPROVED")


def build_warning_comment(
    report: PrSizeReport,
    repo: str = "Rickyy1017/Stellar-Defi-Vault",
    default_branch: str = "main",
    contract_threshold: int = CONTRACT_SECOND_REVIEWER_THRESHOLD,
) -> Optional[str]:
    """Build the markdown warning comment, or None if no warning is warranted."""
    if not report.needs_split_warning and not report.needs_second_reviewer:
        return None

    contributing_url = f"https://github.com/{repo}/blob/{default_branch}/CONTRIBUTING.md"
    maintaining_url = (
        f"https://github.com/{repo}/blob/{default_branch}/MAINTAINING.md"
        "#pr-size-and-review-thresholds"
    )

    sections: list[str] = [WARNING_MARKER]
    if report.needs_split_warning:
        sections.append(
            f"### Large PR warning (`{report.size_label}`)\n\n"
            f"This pull request changes **{report.total_changed_lines}** lines across "
            f"**{len(report.counted_files)}** non-generated file(s)"
            + (
                f" (ignoring **{len(report.ignored_files)}** lockfile/generated file(s))."
                if report.ignored_files
                else "."
            )
            + "\n\n"
            "Large PRs that bundle multiple concerns are harder to review safely. "
            "Please consider splitting this PR into smaller, focused, single-concern PRs "
            f"following our [contributing guidelines]({contributing_url}) and "
            f"[PR size policy]({maintaining_url})."
        )

    if report.needs_second_reviewer:
        sections.append(
            f"### Second reviewer required (`{SECOND_REVIEWER_LABEL}`)\n\n"
            f"This PR modifies **{report.contract_logic_lines}** lines of contract logic "
            f"across {len(report.contract_logic_files)} file(s), which meets or exceeds the "
            f"**{contract_threshold}-line** threshold.\n\n"
            "Per [MAINTAINING.md]("
            f"{maintaining_url}), **2 approving reviews** from maintainers/reviewers "
            "are required before merge."
        )

    return "\n\n".join(sections)


def gh_api(repo: str, path: str, method: str = "GET", payload: Optional[dict] = None):
    cmd = ["gh", "api", f"repos/{repo}{path}", "--method", method]
    if payload is not None:
        cmd.extend(["--input", "-"])
        out = subprocess.check_output(cmd, input=json.dumps(payload), text=True)
    else:
        out = subprocess.check_output(cmd, text=True)
    return json.loads(out) if out.strip() else {}


def gh_api_paginated(repo: str, path: str) -> list:
    sep = "&" if "?" in path else "?"
    out = subprocess.check_output(
        ["gh", "api", f"repos/{repo}{path}{sep}per_page=100", "--paginate", "--slurp"],
        text=True,
    )
    pages = json.loads(out) if out.strip() else []
    items: list = []
    for page in pages:
        if isinstance(page, list):
            items.extend(page)
        else:
            items.append(page)
    return items


def ensure_label(repo: str, name: str, color: str, description: str) -> None:
    try:
        gh_api(repo, "/labels", method="POST", payload={
            "name": name,
            "color": color,
            "description": description,
        })
    except subprocess.CalledProcessError:
        pass


LABEL_META = {
    "size/xs": ("3cbf00", "PR changes < 10 non-generated lines"),
    "size/s": ("5cb85c", "PR changes 10-49 non-generated lines"),
    "size/m": ("f0ad4e", "PR changes 50-249 non-generated lines"),
    "size/l": ("e67e22", "PR changes 250-499 non-generated lines"),
    "size/xl": ("d9534f", "PR changes 500+ non-generated lines; consider splitting"),
    SECOND_REVIEWER_LABEL: (
        "b60205",
        "Contract-logic diff >= 100 lines; requires 2 approving reviews",
    ),
}


def sync_pr_labels_and_comment(
    repo: str,
    pr_number: int,
    default_branch: str = "main",
) -> PrSizeReport:
    files = gh_api_paginated(repo, f"/pulls/{pr_number}/files")
    report = analyze_pr_files(files)

    pr_data = gh_api(repo, f"/pulls/{pr_number}")
    existing_labels = {lbl["name"] for lbl in pr_data.get("labels", [])}

    desired_labels = {report.size_label}
    if report.needs_second_reviewer:
        desired_labels.add(SECOND_REVIEWER_LABEL)

    managed = set(SIZE_LABELS) | {SECOND_REVIEWER_LABEL}
    to_remove = (existing_labels & managed) - desired_labels
    to_add = desired_labels - existing_labels

    for label in sorted(to_add):
        color, desc = LABEL_META[label]
        ensure_label(repo, label, color, desc)

    if to_add:
        gh_api(
            repo,
            f"/issues/{pr_number}/labels",
            method="POST",
            payload={"labels": sorted(to_add)},
        )

    for label in sorted(to_remove):
        encoded = label.replace("/", "%2F")
        try:
            gh_api(repo, f"/issues/{pr_number}/labels/{encoded}", method="DELETE")
        except subprocess.CalledProcessError:
            pass

    comments = gh_api_paginated(repo, f"/issues/{pr_number}/comments")
    existing_comment = next(
        (c for c in comments if WARNING_MARKER in (c.get("body") or "")),
        None,
    )
    body = build_warning_comment(report, repo=repo, default_branch=default_branch)
    if body is not None:
        if existing_comment:
            if (existing_comment.get("body") or "").strip() != body.strip():
                gh_api(
                    repo,
                    f"/issues/comments/{existing_comment['id']}",
                    method="PATCH",
                    payload={"body": body},
                )
        else:
            gh_api(
                repo,
                f"/issues/{pr_number}/comments",
                method="POST",
                payload={"body": body},
            )
    elif existing_comment:
        gh_api(repo, f"/issues/comments/{existing_comment['id']}", method="DELETE")

    return report


def check_second_reviewer_gate(repo: str, pr_number: int) -> int:
    files = gh_api_paginated(repo, f"/pulls/{pr_number}/files")
    report = analyze_pr_files(files)
    if not report.needs_second_reviewer:
        print(
            f"OK: contract-logic changes ({report.contract_logic_lines} lines) "
            f"below {CONTRACT_SECOND_REVIEWER_THRESHOLD}-line threshold."
        )
        return 0

    pr_data = gh_api(repo, f"/pulls/{pr_number}")
    author_login = (pr_data.get("user") or {}).get("login") or ""
    reviews = gh_api_paginated(repo, f"/pulls/{pr_number}/reviews")
    approvals = count_approvals(reviews, author_login)
    if approvals < 2:
        print(
            f"FAIL: contract-logic changes total {report.contract_logic_lines} lines "
            f"(>= {CONTRACT_SECOND_REVIEWER_THRESHOLD} threshold); "
            f"{approvals}/2 approving reviews received.",
            file=sys.stderr,
        )
        return 1

    print(
        f"OK: contract-logic changes total {report.contract_logic_lines} lines; "
        f"{approvals}/2 approving reviews received."
    )
    return 0


def main() -> int:
    mode = sys.argv[1]
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))
    pr = event["pull_request"]
    repo = os.environ["GITHUB_REPOSITORY"]
    pr_number = int(pr["number"])
    default_branch = (event.get("repository") or {}).get("default_branch") or "main"

    if mode == "label":
        report = sync_pr_labels_and_comment(repo, pr_number, default_branch=default_branch)
        print(
            f"Applied {report.size_label} ({report.total_changed_lines} lines; "
            f"contract_logic={report.contract_logic_lines}; "
            f"second_reviewer={report.needs_second_reviewer})."
        )
        return 0
    if mode == "check-reviewers":
        return check_second_reviewer_gate(repo, pr_number)
    raise ValueError(f"Unknown mode: {mode!r} (expected 'label' or 'check-reviewers')")


if __name__ == "__main__":
    raise SystemExit(main())

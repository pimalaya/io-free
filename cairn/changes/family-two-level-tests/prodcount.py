"""Count production and test code lines of a repository, per language.

Usage:

    nix-shell -p python3 tokei --run \
        'python3 -I prodcount.py REPO [REF] [--files] [--json]'

REPO is the path of a git repository. REF is a git ref (branch, tag,
commit, origin/master...): the tree at REF is exported with `git archive`
into a scratch directory, counted, then deleted. Without REF the working
tree is counted: every tracked file plus every untracked one git does not
ignore (`git ls-files -co --exclude-standard`), as it is on disk.

Lines are tokei's code lines: no blanks, no comments. A line is a test
line when it is:

- inside an item gated by a `cfg` whose predicate needs `test`: `test`,
  `all(test, ...)`, `any(...)` whose every branch needs it; `not(test)`
  never does. The item is brace-matched from its attributes to its closing
  `}`, or to its `;` or `,` when it has no body (`#[cfg(test)] mod x;`,
  a `use`, a `const`, a field). The file a gated `mod x;` declares, and
  every module file under it, is test code as a whole. A file opening on
  `#![cfg(test)]` is test code as a whole.
- in a file named tests.rs;
- under a directory named tests/, benches/, examples/ or fuzz/;
- for Java and Kotlin, under a src/test/ or src/androidTest/ tree.

cairn/ is left out entirely, so are .git/ and anything outside the tree
git knows. Every other line is a production line.

The report prints, per language, the production and the test code lines
and their totals; --files adds the test-gated regions found per Rust file,
--json prints the counts as JSON.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

TEST_DIRS = {"tests", "benches", "examples", "fuzz"}
JVM_TEST_TREES = (("src", "test"), ("src", "androidTest"))
JVM_EXTENSIONS = (".java", ".kt", ".kts")
ITEM_WITH_BODY = re.compile(
    r"^(?:pub(?:\s*\([^)]*\))?\s+)?(?:(?:const|async|unsafe|extern\s*(?:\"[^\"]*\")?|default)\s+)*"
    r"(fn|mod|impl|struct|enum|trait|union|macro_rules!)\b"
)


def usage():
    print(__doc__.strip())
    sys.exit(2)


def git(repo, *args, **kwargs):
    return subprocess.run(
        ["git", "-C", repo, *args], check=True, stdout=subprocess.PIPE, **kwargs
    ).stdout


def export(repo, ref, into):
    """Writes the tree at `ref` of `repo` under `into`."""
    archive = git(repo, "archive", "--format=tar", ref)
    subprocess.run(["tar", "-x", "-C", into], input=archive, check=True)


def listed(repo):
    """The working tree's files git tracks or would track, relative."""
    out = git(repo, "ls-files", "-co", "--exclude-standard", "-z")
    files = [f for f in out.decode().split("\0") if f]
    return [f for f in files if os.path.isfile(os.path.join(repo, f))]


def walked(root):
    files = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d != ".git"]
        for name in filenames:
            files.append(os.path.relpath(os.path.join(dirpath, name), root))
    return files


# Rust scanning.


def mask(text):
    """The text with every comment, string and char literal blanked out to
    spaces (newlines kept), so braces and keywords are found by position."""
    out = list(text)
    i, n = 0, len(text)

    def blank(a, b):
        for k in range(a, b):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = text[i]
        if text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            blank(i, j)
            i = j
        elif text.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if text.startswith("/*", j):
                    depth, j = depth + 1, j + 2
                elif text.startswith("*/", j):
                    depth, j = depth - 1, j + 2
                else:
                    j += 1
            blank(i, j)
            i = j
        elif re.match(r'b?r#*"', text[i : i + 300]) and (
            i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")
        ):
            m = re.match(r'b?r(#*)"', text[i:])
            if not m:
                i += 1
                continue
            end = '"' + m.group(1)
            j = text.find(end, i + m.end())
            j = n if j < 0 else j + len(end)
            blank(i, j)
            i = j
        elif c == '"' or (c == "b" and text.startswith('b"', i)):
            j = i + (2 if c == "b" else 1)
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            blank(i, j + 1)
            i = j + 1
        elif c == "'":
            if text.startswith("\\", i + 1):
                j = text.find("'", i + 3)
                blank(i, j + 1)
                i = j + 1
            elif i + 2 < n and text[i + 2] == "'":
                blank(i, i + 3)
                i += 3
            else:
                i += 1
        else:
            i += 1
    return "".join(out)


def matching(masked, i, open_, close):
    """Index just past the `close` matching the `open_` at `i`."""
    depth = 0
    for j in range(i, len(masked)):
        if masked[j] == open_:
            depth += 1
        elif masked[j] == close:
            depth -= 1
            if depth == 0:
                return j + 1
    return len(masked)


def split_args(s):
    args, depth, cur = [], 0, ""
    for ch in s:
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        if ch == "," and depth == 0:
            args.append(cur.strip())
            cur = ""
        else:
            cur += ch
    if cur.strip():
        args.append(cur.strip())
    return args


def needs_test(pred):
    """Whether a cfg predicate can only hold under `test`."""
    pred = pred.strip()
    if pred == "test":
        return True
    m = re.match(r"^(all|any|not)\s*\((.*)\)$", pred, re.S)
    if not m:
        return False
    kind, args = m.group(1), split_args(m.group(2))
    if kind == "all":
        return any(needs_test(a) for a in args)
    if kind == "any":
        return bool(args) and all(needs_test(a) for a in args)
    return False


def skip_space(masked, i):
    while i < len(masked) and masked[i].isspace():
        i += 1
    return i


def item_end(masked, i):
    """Index just past the item starting at `i` (its attributes skipped)."""
    n = len(masked)
    while True:
        i = skip_space(masked, i)
        if masked.startswith("#[", i):
            i = matching(masked, i + 1, "[", "]")
        else:
            break
    head = masked[i : i + 200]
    with_body = ITEM_WITH_BODY.match(head)
    semicolon_only = re.match(
        r"^(?:pub(?:\s*\([^)]*\))?\s+)?(const|static|use|type|let|extern\s+crate)\b", head
    )
    depth = 0
    angles = 0
    j = i
    while j < n:
        ch = masked[j]
        if ch == "<" and not with_body and not semicolon_only:
            if masked[j + 1 : j + 2] not in ("=", "<"):
                angles += 1
        elif ch == ">" and angles and masked[j - 1] not in "-=>":
            angles -= 1
        if ch in "([{":
            depth += 1
            if ch == "{" and depth == 1 and with_body:
                return matching(masked, j, "{", "}")
        elif ch in ")]}":
            depth -= 1
            if depth < 0:
                return j
            if depth == 0 and ch == "}" and not with_body:
                k = skip_space(masked, j + 1)
                if k < n and masked[k] in ";,":
                    return k + 1
                if k < n and masked[k] == ".":
                    j += 1
                    continue
                if not semicolon_only:
                    return j + 1
        elif ch == ";" and depth == 0:
            return j + 1
        elif ch == "," and depth == 0 and not angles and not with_body and not semicolon_only:
            return j + 1
        j += 1
    return n


CFG = re.compile(r"#\[cfg\s*\(")
MOD_DECL = re.compile(
    r"^(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(r#)?(\w+)\s*;", re.S
)
PATH_ATTR = re.compile(r'#\[path\s*=\s*"([^"]+)"\s*\]')


def gated_regions(text):
    """The (start, end) offsets of every item a test-only cfg gates, and the
    module names (with their path attribute) a gated `mod x;` declares."""
    masked = mask(text)
    regions, mods = [], []
    if re.match(r"\s*(//[^\n]*\n\s*)*#!\[cfg\s*\(", masked) or re.search(
        r"^\s*#!\[cfg\s*\(", masked, re.M
    ):
        for m in re.finditer(r"#!\[cfg\s*\(", masked):
            end = matching(masked, m.end() - 1, "(", ")")
            if needs_test(masked[m.end() : end - 1]):
                return [(0, len(text))], [], True
    pos = 0
    while True:
        m = CFG.search(masked, pos)
        if not m:
            break
        start = m.start()
        close = matching(masked, m.end() - 1, "(", ")")
        pred = masked[m.end() : close - 1]
        if not needs_test(pred):
            pos = close
            continue
        attr_end = matching(masked, start + 1, "[", "]")
        end = item_end(masked, attr_end)
        item = masked[attr_end:end]
        stripped = re.sub(r"#\[[^\]]*\]", "", item).strip()
        decl = MOD_DECL.match(stripped)
        if decl:
            path = PATH_ATTR.search(text[start:end])
            mods.append((decl.group(2), path.group(1) if path else None))
        regions.append((start, end))
        pos = end
    return regions, mods, False


def module_dir(rel):
    """The directory a file's `mod x;` children live in."""
    base = os.path.basename(rel)
    stem = os.path.splitext(rel)[0]
    if base in ("mod.rs", "lib.rs", "main.rs", "build.rs"):
        return os.path.dirname(rel)
    return stem


def child_files(rel, name, path_attr, present):
    """The module files `mod name;` in `rel` names, among `present`."""
    if path_attr:
        cand = os.path.normpath(os.path.join(os.path.dirname(rel), path_attr))
        return [cand] if cand in present else []
    d = module_dir(rel)
    for cand in (os.path.join(d, name + ".rs"), os.path.join(d, name, "mod.rs")):
        cand = os.path.normpath(cand)
        if cand in present:
            return [cand]
    return []


def declared_mods(text):
    masked = mask(text)
    out = []
    for m in re.finditer(r"(?m)^[ \t]*((?:#\[[^\]]*\]\s*)*)(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(r#)?(\w+)\s*;", masked):
        path = PATH_ATTR.search(text[m.start() : m.end()])
        out.append((m.group(3), path.group(1) if path else None))
    return out


def subtree(rel, present, texts):
    """`rel` and every module file it declares, recursively."""
    out, todo = set(), [rel]
    while todo:
        f = todo.pop()
        if f in out:
            continue
        out.add(f)
        for name, path_attr in declared_mods(texts(f)):
            todo.extend(child_files(f, name, path_attr, present))
    return out


# Classification.


def in_test_dir(rel):
    parts = rel.split(os.sep)
    if any(p in TEST_DIRS for p in parts[:-1]):
        return True
    if rel.endswith(JVM_EXTENSIONS):
        for a, b in JVM_TEST_TREES:
            for k in range(len(parts) - 2):
                if parts[k] == a and parts[k + 1] == b:
                    return True
    return False


def split_tree(root, files, prod_dir, test_dir, report):
    """Writes each file of `root` under `prod_dir` or `test_dir`, a Rust file
    split line by line between both."""
    files = [f for f in files if not f.split(os.sep)[0] == "cairn"]
    present = set(files)
    cache = {}

    def texts(rel):
        if rel not in cache:
            with open(os.path.join(root, rel), encoding="utf-8", errors="replace") as fh:
                cache[rel] = fh.read()
        return cache[rel]

    whole_test = set()
    partial = {}
    for rel in sorted(files):
        if not rel.endswith(".rs"):
            continue
        if in_test_dir(rel) or os.path.basename(rel) == "tests.rs":
            continue
        regions, mods, whole = gated_regions(texts(rel))
        if whole:
            whole_test.add(rel)
            continue
        if regions:
            partial[rel] = regions
            for name, path_attr in mods:
                for child in child_files(rel, name, path_attr, present):
                    whole_test |= subtree(child, present, texts)
    for rel in sorted(files):
        src = os.path.join(root, rel)
        is_test = (
            in_test_dir(rel)
            or (rel.endswith(".rs") and os.path.basename(rel) == "tests.rs")
            or rel in whole_test
        )
        if rel in partial and not is_test:
            text = texts(rel)
            lines = text.split("\n")
            starts = [0]
            for line in lines[:-1]:
                starts.append(starts[-1] + len(line) + 1)
            gated = [False] * len(lines)
            for a, b in partial[rel]:
                la = line_of(starts, a)
                lb = line_of(starts, max(a, b - 1))
                for k in range(la, lb + 1):
                    gated[k] = True
                report.append((rel, la + 1, lb + 1))
            write(prod_dir, rel, "\n".join("" if g else l for l, g in zip(lines, gated)))
            write(test_dir, rel, "\n".join(l if g else "" for l, g in zip(lines, gated)))
        else:
            dest = os.path.join(test_dir if is_test else prod_dir, rel)
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            if not os.path.islink(src):
                shutil.copyfile(src, dest)


def line_of(starts, offset):
    lo, hi = 0, len(starts) - 1
    while lo < hi:
        mid = (lo + hi + 1) // 2
        if starts[mid] <= offset:
            lo = mid
        else:
            hi = mid - 1
    return lo


def write(base, rel, text):
    dest = os.path.join(base, rel)
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    with open(dest, "w", encoding="utf-8") as fh:
        fh.write(text)


def tokei(path):
    if not os.listdir(path):
        return {}
    out = subprocess.run(
        ["tokei", "--no-ignore", "--hidden", "-o", "json", path],
        check=True,
        stdout=subprocess.PIPE,
    ).stdout
    data = json.loads(out)
    return {lang: v["code"] for lang, v in data.items() if lang != "Total" and v["code"]}


def main(argv):
    args = [a for a in argv if not a.startswith("--")]
    flags = {a for a in argv if a.startswith("--")}
    if not args or len(args) > 2 or "--help" in flags:
        usage()
    repo = os.path.abspath(args[0])
    ref = args[1] if len(args) == 2 else None
    scratch = tempfile.mkdtemp(prefix="prodcount-")
    try:
        if ref:
            root = os.path.join(scratch, "tree")
            os.makedirs(root)
            export(repo, ref, root)
            files = walked(root)
        else:
            root = repo
            files = listed(repo)
        prod_dir = os.path.join(scratch, "prod")
        test_dir = os.path.join(scratch, "test")
        os.makedirs(prod_dir)
        os.makedirs(test_dir)
        report = []
        split_tree(root, files, prod_dir, test_dir, report)
        prod, test = tokei(prod_dir), tokei(test_dir)
    finally:
        shutil.rmtree(scratch, ignore_errors=True)

    langs = sorted(set(prod) | set(test), key=lambda l: -(prod.get(l, 0) + test.get(l, 0)))
    if "--json" in flags:
        print(json.dumps({"repo": repo, "ref": ref, "production": prod, "test": test}, indent=2))
        return
    label = ref or "working tree"
    print(f"{repo} @ {label}")
    print(f"{'language':<20} {'production':>11} {'test':>9}")
    for lang in langs:
        print(f"{lang:<20} {prod.get(lang, 0):>11} {test.get(lang, 0):>9}")
    print(f"{'total':<20} {sum(prod.values()):>11} {sum(test.values()):>9}")
    if "--files" in flags:
        print()
        for rel, a, b in report:
            print(f"{rel}:{a}-{b}")


if __name__ == "__main__":
    main(sys.argv[1:])

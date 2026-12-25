"""Structural check for explicit public functions in the native library."""
from pathlib import Path
import re

SRC = Path(__file__).resolve().parents[1] / "osc7501/src"
# Preserve offsets for diagnostics. Do not count examples in comments or literals.
SKIP = re.compile(r'''//[^\n]*|/\*|\*/|(?:br|r)(\#*)".*?"\1|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\\n])' ''',
                  re.S | re.X)
BLOCK = re.compile(r"/\*|\*/")
PUBLIC = re.compile(r"\bpub\s+(?:(?:unsafe|const|async)\s+)*fn\s+(\w+)")
CLAUSE = re.compile(r"\b(requires|ensures)(?:\s+\w+)?\s*$")


def mask(source):
    chars = list(source)
    pos = 0
    depth = 0
    while True:
        match = (BLOCK if depth else SKIP).search(source, pos)
        if not match:
            if depth:
                raise ValueError("Unclosed block comment")
            return "".join(chars)
        start = pos if depth else match.start()
        pos = match.end()
        if match[0] == "/*":
            depth += 1
        elif depth and match[0] == "*/":
            depth -= 1
        chars[start:pos] = " " * (pos - start)


def header(text):
    """Read clauses up to the opening brace of the function body."""
    clauses = []
    first = None
    depth = 0
    for m in re.finditer(r"[{};]", text):
        if depth == 0:
            clause = CLAUSE.search(text[:m.start()])
            if not clause or m[0] != "{":
                return text[:first if first is not None else m.start()], " ".join(clauses)
            if first is None:
                first = clause.start()
            start = m.end()
        if m[0] == "{":
            depth += 1
        elif m[0] == "}":
            depth -= 1
            if not depth and clause[1] == "ensures":
                clauses.append(text[start:m.start()])
    raise ValueError("Missing function body")


def check(root):
    count = 0
    errors = []
    for path in sorted(root.rglob("*")):
        if path.suffix == ".rs":
            errors.append(f"{path}: expected a native .rt module")
        if path.suffix != ".rt":
            continue
        source = path.read_text()
        text = mask(source)
        for match in PUBLIC.finditer(text):
            count += 1
            signature, post = header(text[match.end():])
            line = source.count("\n", 0, match.start()) + 1
            location = f"{path}:{line} {match[1]}"
            if not post.strip():
                errors.append(f"{location}: missing ensures")
            elif "->" in signature and not re.search(r"\bresult\b", post):
                errors.append(f"{location}: missing result postcondition")
            if re.search(r"&\s*mut\s+self\b", signature) and not re.search(r"\bself\s*\.\s*new\b", post):
                errors.append(f"{location}: missing self.new postcondition")
    if not count:
        errors.append("No public functions found")
    if errors:
        raise ValueError("\n".join(errors))
    return count


if __name__ == "__main__":
    print(f"Checked postconditions on {check(SRC)} public functions")

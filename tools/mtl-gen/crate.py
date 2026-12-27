"""Reads the enums, structs, classes and protocols of Apple's frameworks from the sources of the objc2 crates."""

import re
from pathlib import Path

CRATES = ["objc2-metal", "objc2-quartz-core", "objc2-foundation", "objc2-core-foundation", "objc2-app-kit"]
FILES = {
    "objc2-foundation": ["NSURL", "NSString", "NSError", "NSArray", "NSProcessInfo", "NSRange"],
    "objc2-app-kit": ["NSView", "NSWindow", "NSScreen"],
    "objc2-core-foundation": ["CFCGTypes", "CGGeometry"],
    "objc2-quartz-core": ["CALayer", "CAMetalLayer"],
}
VERSION = "0.3.2"

METHOD = re.compile(
    r"#\[unsafe\(method\(([^)]*)\)\)\]\s*(?:#\[[^\n]*\]\s*)*(?:pub )?(?:unsafe )?(?:extern \"[^\"]*\" )?fn (\w+)\((.*?)\)(?:\s*->\s*([^;]*?))?(?:\s*where[^;]*)?;", re.S)


def split(text):
    """The parts between the commas that are in no bracket."""
    parts, depth, at = [], 0, 0
    for i, c in enumerate(text):
        if c in "<([{":
            depth += 1
        elif c in ")]}" or c == ">" and text[i - 1] != "-":
            depth -= 1
        elif c == "," and depth == 0:
            parts.append(text[at:i])
            at = i + 1
    parts.append(text[at:])
    return [p.strip() for p in parts if p.strip()]


class Method:
    def __init__(self, selector, name, params, ret):
        self.has_error = selector.endswith(":_")
        self.selector = selector[:-1] if self.has_error else selector
        params = split(params)
        self.is_class = not params or not re.match(r"&self$|this: ", params[0])
        self.params = [tuple(x.strip() for x in p.split(":", 1)) for p in (params if self.is_class else params[1:])]
        self.ret = " ".join(ret.split()) if ret else None


class Crates:
    def __init__(self, registry):
        self.enums, self.structs, self.owners, self.parents, self.aliases, self.crate, self.numbers = {}, {}, {}, {}, {}, {}, {}
        self.is_protocol, self.flags = set(), set()
        for crate in CRATES:
            folder = Path(registry) / f"{crate}-{VERSION}" / "src"
            files = [f for f in folder.rglob("*.rs") if crate not in FILES or f.stem in FILES[crate] or f.stem.lower() in ("range", "geometry", "string", "process_info")]
            if not files:
                raise SystemExit(f"{folder} has no sources")
            for file in sorted(files):
                self.read(crate, file.read_text(encoding="utf-8"))

    def read(self, crate, text):
        text = re.sub(r"^\s*//.*$", "", text, flags=re.M)
        text = re.sub(r"#\[cfg\((?:[^()]|\((?:[^()]|\([^()]*\))*\))*\)\]", "", text)
        text = re.sub(r"#\[(doc|deprecated)[^\n]*\]", "", text)
        for name, ty in re.findall(r"^#\[repr\(transparent\)\]\s*#\[derive[^\n]*\]\s*pub struct (\w+)\(pub (\w+)\);", text, re.M):
            values = {}
            for body in re.findall(rf"^impl {name} \{{\n(.*?)^\}}", text, re.M | re.S):
                values.update(re.findall(r"pub const (\w+): Self = Self\((.*?)\);", body))
            for body in re.findall(rf"impl {name}: \w+ \{{\n(.*?)\n    \}}", text, re.S):
                values.update(re.findall(r"const (\w+) = (.*?);", body))
            if f"impl {name}: " in text:
                self.flags.add(name)
            self.enums[name] = (ty, values)
            self.crate[name] = crate
        for name, body in re.findall(r"^#\[repr\(C\)\]\s*#\[derive[^\n]*\]\s*pub struct (\w+) \{(.*?)^\}", text, re.M | re.S):
            self.structs[name] = [(f, " ".join(t.split())) for f, t in re.findall(r"(?:pub(?:\(crate\))? )?(\w+): ([^,]+(?:; \d+\])?),", body)]
            self.crate[name] = crate
        for name, ty in re.findall(r"^pub type (\w+) = ([^;]+);", text, re.M):
            self.aliases[name] = " ".join(ty.split())
        for name, value in re.findall(r"^pub const (\w+): \w+ = (.*?);", text, re.M | re.S):
            self.numbers[name] = " ".join(value.split())
        for supers, name in re.findall(r"extern_class!\(.*?#\[unsafe\(super\(([^)]*)\)[^\n]*\)?\]\s*(?:#\[[^\n]*\]\s*)*pub struct (\w+)", text, re.S):
            self.parents[name] = [s.strip() for s in supers.split(",")]
            self.crate[name] = crate
        for supers, name in re.findall(r"#\[unsafe\(super\((.*?)\)[^\n]*\]\s*(?:#\[[^\n]*\]\s*)*pub struct (\w+)", text, re.S):
            self.parents[name] = [re.sub(r"<.*", "", s.strip()) for s in supers.split(",")]
            self.crate[name] = crate
        for name, supers, body in re.findall(r"pub unsafe trait (\w+):\s*([^{]*)\{(.*?)\n    \}\n\);", text, re.S):
            self.is_protocol.add(name)
            self.parents[name] = [s.strip() for s in supers.split("+")]
            self.crate[name] = crate
            self.owners.setdefault(name, {}).update(self.methods(body))
        for name, body in re.findall(r"^impl(?:<[^>]*>)? (\w+)(?:<[^>]*>)? \{\s*extern_methods!\((.*?)\n    \);", text, re.M | re.S):
            self.owners.setdefault(name, {}).update(self.methods(body))

    def methods(self, body):
        found = [Method(*m) for m in METHOD.findall(body)]
        return {("+" if m.is_class else "") + m.selector: m for m in found}

    def method(self, owner, selector):
        """The method of `owner`, or of the first of what it comes from that has it."""
        own = self.owners.get(owner, {})
        if selector in own:
            return own[selector]
        for parent in self.parents.get(owner, []):
            found = self.method(parent, selector)
            if found:
                return found
        return None

    def value(self, text, ty=None):
        """The number a constant is."""
        text = re.sub(r"(\w+)::(\w+)\.(?:0|bits\(\))", lambda m: str(self.value(self.enums[m[1]][1][m[2]])), text)
        text = re.sub(r"\bNS(?:UI|I)ntegerMax\b", str(2**63 - 1), text)
        text = re.sub(r"\b[A-Za-z_]\w*\b(?!\()", lambda m: str(self.value(self.numbers[m[0]])) if m[0] in self.numbers else m[0], text)
        text = re.sub(r"\b(\d\w*)(?:u|i)(?:8|16|32|64|size)\b", r"\1", text)
        text = re.sub(r" as \w+", "", text)
        text = re.sub(r"!0\b", str(2**64 - 1), text)
        if not re.fullmatch(r"[\s0-9a-fA-Fx()<>|&*+~_-]*", text):
            raise ValueError(text)
        return eval(text)  # Only digits and operators are left.

# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
"""Convert docs/USER_MANUAL.md to docs/USER_MANUAL.docx (headings, paragraphs, bullets, numbered lists, tables, code)."""
import re
import sys
from pathlib import Path

from docx import Document
from docx.shared import Pt, RGBColor

ROOT = Path(__file__).resolve().parents[1]
SRC, OUT = ROOT / "docs" / "USER_MANUAL.md", ROOT / "docs" / "USER_MANUAL.docx"


def runs(par, text):
    for tok in re.split(r"(\*\*[^*]+\*\*|`[^`]+`|\*[^*]+\*)", text):
        if not tok:
            continue
        if tok.startswith("**"):
            par.add_run(tok[2:-2]).bold = True
        elif tok.startswith("`"):
            r = par.add_run(tok[1:-1])
            r.font.name = "Consolas"
        elif tok.startswith("*") and len(tok) > 2:
            par.add_run(tok[1:-1]).italic = True
        else:
            par.add_run(tok)


def main():
    doc = Document()
    sec = doc.sections[0]
    lines = SRC.read_text(encoding="utf-8").splitlines()
    i = 0
    notice = lines[2].strip("*")
    for s in (sec.header, sec.footer):
        p = s.paragraphs[0]
        r = p.add_run(notice)
        r.bold = True
        r.font.size = Pt(8)
        r.font.color.rgb = RGBColor(0xB3, 0x26, 0x1E)
    while i < len(lines):
        ln = lines[i]
        if ln.startswith("```"):
            i += 1
            buf = []
            while i < len(lines) and not lines[i].startswith("```"):
                buf.append(lines[i])
                i += 1
            p = doc.add_paragraph()
            r = p.add_run("\n".join(buf))
            r.font.name = "Consolas"
            r.font.size = Pt(9)
        elif ln.startswith("|"):
            rows = []
            while i < len(lines) and lines[i].startswith("|"):
                if not re.fullmatch(r"\|[-| ]+\|", lines[i]):
                    rows.append([c.strip() for c in re.split(r"(?<!\\)\|", lines[i].strip().strip("|"))])
                i += 1
            t = doc.add_table(rows=len(rows), cols=max(len(r) for r in rows))
            t.style = "Light Grid Accent 1"
            for ri, row in enumerate(rows):
                for ci, cell in enumerate(row):
                    par = t.cell(ri, ci).paragraphs[0]
                    runs(par, cell)
                    if ri == 0:
                        for r in par.runs:
                            r.bold = True
            doc.add_paragraph()
            continue
        elif ln.startswith("#"):
            n = len(ln) - len(ln.lstrip("#"))
            doc.add_heading(ln[n:].strip(), level=min(n - 1, 3) if n > 1 else 0)
        elif re.match(r"^\s*\* ", ln):
            runs(doc.add_paragraph(style="List Bullet" if not ln.startswith("  ") else "List Bullet 2"), ln.strip()[2:])
        elif re.match(r"^\d+\. ", ln):
            runs(doc.add_paragraph(style="List Number"), re.sub(r"^\d+\. ", "", ln))
        elif ln.strip():
            runs(doc.add_paragraph(), ln.strip())
        i += 1
    doc.core_properties.author = "Roy Woods"
    doc.core_properties.title = "cantata-blood-panel-demo user manual (NOT MEDICAL ADVICE)"
    doc.save(OUT)
    print("wrote", OUT)


if __name__ == "__main__":
    sys.exit(main())

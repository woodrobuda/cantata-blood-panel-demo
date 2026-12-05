# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
"""Run the saved Cantata workspace once per visit using khoros-cantata-python (imported, unmodified)."""
from __future__ import annotations

from pathlib import Path
from typing import Iterable

from khoros_cantata.kernel import DataObject, Port
from khoros_cantata.workspace_runtime import (HistoricalWorkspaceParser, NativeOperatorRegistry,
                                              WorkspaceExecutor, parse_command)

from .glyphs import GLYPHS, ChartSink, Glyph, Source

TOOLBOX = "LABS"
WORKSPACE_FILE = Path(__file__).resolve().parent / "data" / "lab_panel.wk"


def build_registry() -> NativeOperatorRegistry:
    reg = NativeOperatorRegistry()
    for oname, cls in GLYPHS.items():
        def unbound(p, i, oname=oname):
            raise RuntimeError(f"{TOOLBOX}:{oname} must be bound to a stateful glyph instance")
        reg.register(TOOLBOX, oname, unbound, list(cls.inputs), list(cls.outputs))
    return reg


def _bind(node, glyph: Glyph):
    def execute(n):
        vals = {k: p.data.value for k, p in n.inputs.items() if p.dav and p.data is not None}
        for name, val in glyph.step(vals).items():
            port = n.outputs.get(name) or Port(name, n, "output"); n.outputs[name] = port
            port.publish(DataObject(val, temporary=True, modified=True))
    node.executor = execute


class PanelPipeline:
    def __init__(self, workspace_path: Path = WORKSPACE_FILE):
        hws = HistoricalWorkspaceParser().parse(Path(workspace_path))
        self.ws = WorkspaceExecutor(build_registry()).restore(hws)
        glyphs: list[Glyph] = []
        for node in self.ws.nodes.values():
            oname = node.context["oname"].lower()
            if node.context["toolbox"].upper() != TOOLBOX or oname not in GLYPHS:
                raise ValueError(f"unsupported glyph in workspace: {node.context['toolbox']}:{oname}")
            g = GLYPHS[oname](parse_command(node.context["command"])[1])
            glyphs.append(g); _bind(node, g)
        sources = [g for g in glyphs if isinstance(g, Source)]
        sinks = [g for g in glyphs if isinstance(g, ChartSink)]
        if len(sources) != 1 or len(sinks) != 1:
            raise ValueError("workspace needs exactly one lsource and one lchart glyph")
        self.source, self.chart, self.visits = sources[0], sinks[0], 0

    def push(self, visit: dict) -> None:
        self.source.current = visit
        self.ws.reset()
        if not self.ws.run():
            raise self.ws.error or RuntimeError("workspace failed")
        self.visits += 1

    def run(self, visits: Iterable[dict]) -> int:
        for v in visits:
            self.push(v)
        return self.visits

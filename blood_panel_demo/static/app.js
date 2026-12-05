// Copyright 2026 Roy Woods. Apache-2.0. Renders only via textContent / SVG attributes (no HTML-string injection).
(async function () {
  const NS = "http://www.w3.org/2000/svg";
  const state = await (await fetch("/api/state")).json();
  const $ = (id) => document.getElementById(id);
  $("disc").textContent = state.disclaimer.replace(/^NOT MEDICAL ADVICE\.\s*/, "");
  const pSel = $("patient"), vSel = $("visit");
  const el = (tag, text, cls) => { const e = document.createElement(tag); if (text != null) e.textContent = text; if (cls) e.className = cls; return e; };
  const svg = (tag, attrs) => { const e = document.createElementNS(NS, tag); for (const k in attrs) e.setAttribute(k, attrs[k]); return e; };
  const cls = (s) => s.split(" ")[0];
  const fmt = (v, m) => v.toFixed(m.decimals);

  function rangeBar(a) {
    const W = 160, H = 16, lo = -0.5, hi = 1.5;               // view spans 50% of range width beyond each limit
    const x = (p) => Math.max(0, Math.min(W, ((p - lo) / (hi - lo)) * W));
    const s = svg("svg", { width: W, height: H, viewBox: `0 0 ${W} ${H}`, role: "img", "aria-label": a.status });
    s.appendChild(svg("rect", { class: "track", x: 0, y: 5, width: W, height: 6 }));
    s.appendChild(svg("rect", { class: "band", x: x(0), y: 3, width: x(1) - x(0), height: 10 }));
    s.appendChild(svg("circle", { class: "mk-" + cls(a.status), cx: x(a.pos), cy: 8, r: 5 }));
    return s;
  }
  function spark(recs, code) {
    const W = 120, H = 28, pts = recs.map((r) => r.analytes[code].pos);
    const lo = Math.min(-0.2, ...pts), hi = Math.max(1.2, ...pts);
    const x = (i) => (recs.length < 2 ? W / 2 : (i / (recs.length - 1)) * (W - 8) + 4);
    const y = (p) => H - 3 - ((p - lo) / (hi - lo)) * (H - 6);
    const s = svg("svg", { width: W, height: H, viewBox: `0 0 ${W} ${H}`, role: "img", "aria-label": "trend across visits" });
    s.appendChild(svg("rect", { class: "band", x: 0, y: y(1), width: W, height: Math.max(1, y(0) - y(1)) }));
    s.appendChild(svg("polyline", { class: "line", points: pts.map((p, i) => `${x(i).toFixed(1)},${y(p).toFixed(1)}`).join(" ") }));
    pts.forEach((p, i) => s.appendChild(svg("circle", { class: "mk-" + cls(recs[i].analytes[code].status), cx: x(i), cy: y(p), r: 2.5 })));
    return s;
  }
  function render() {
    const recs = state.patients[pSel.value], idx = Number(vSel.value), r = recs[idx];
    const sum = $("summary"); sum.textContent = "";
    const c = r.summary.counts;
    sum.appendChild(el("strong", `${pSel.value} (${r.sex}), visit ${r.date}: `));
    sum.appendChild(document.createTextNode(`${c["below range"]} below range, ${c["within range"]} within range, ${c["above range"]} above range of ${r.summary.total} values. `));
    sum.appendChild(el("em", "This is a comparison with illustrative ranges, not an interpretation."));
    const tb = document.querySelector("#panel tbody"); tb.textContent = "";
    let group = null;
    for (const code in r.analytes) {
      const a = r.analytes[code], m = state.analytes[code];
      if (m.group !== group) { group = m.group; const g = el("tr", null, "group"); const td = el("td", group); td.colSpan = 6; g.appendChild(td); tb.appendChild(g); }
      const tr = document.createElement("tr");
      tr.appendChild(el("td", m.name + (m.derived ? " (derived)" : "")));
      tr.appendChild(el("td", `${fmt(a.value, m)} ${m.unit}`));
      const pb = el("td"); pb.appendChild(rangeBar(a)); pb.appendChild(el("div", `range ${a.low}-${a.high}`, "near")); tr.appendChild(pb);
      const st = el("td", a.status, cls(a.status)); if (a.near_edge) st.appendChild(el("div", "near edge of range", "near")); tr.appendChild(st);
      tr.appendChild(el("td", a.pct == null ? "first visit" : `${a.direction} ${a.pct >= 0 ? "+" : ""}${a.pct.toFixed(1)}%` + (a.streak > 1 ? `; outside range ${a.streak} visits running` : "")));
      const sp = el("td"); sp.appendChild(spark(recs.slice(0, idx + 1), code)); tr.appendChild(sp);
      tb.appendChild(tr);
    }
  }
  function fillVisits() {
    vSel.textContent = "";
    state.patients[pSel.value].forEach((r, i) => { const o = el("option", r.date); o.value = i; vSel.appendChild(o); });
    vSel.value = state.patients[pSel.value].length - 1; render();
  }
  Object.keys(state.patients).forEach((p) => { const o = el("option", p); o.value = p; pSel.appendChild(o); });
  pSel.addEventListener("change", fillVisits); vSel.addEventListener("change", render);
  fillVisits();
})();

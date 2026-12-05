# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
"""Regenerate blood_panel_demo/data/synthetic_panels.csv (deterministic, entirely made-up numbers).

Patients are fictional archetypes with ids SYNTH-A/B/C; dates are arbitrary.
No real person's data was used or consulted.
"""
import csv
import random
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "blood_panel_demo" / "data" / "synthetic_panels.csv"

BASE = {"WBC": 7.0, "RBC": 4.8, "HGB": 14.0, "HCT": 42.0, "MCV": 90.0, "PLT": 260.0, "NA": 140.0, "K": 4.2,
        "CL": 103.0, "CO2": 25.0, "BUN": 14.0, "CREAT": 0.9, "GLU": 88.0, "CA": 9.5, "ALT": 25.0, "AST": 24.0}
NOISE = {"WBC": 0.6, "RBC": 0.12, "HGB": 0.3, "HCT": 0.8, "MCV": 1.0, "PLT": 15, "NA": 1.0, "K": 0.15,
         "CL": 1.0, "CO2": 1.0, "BUN": 1.2, "CREAT": 0.04, "GLU": 4.0, "CA": 0.15, "ALT": 4.0, "AST": 3.5}
DIGITS = {"RBC": 2, "CREAT": 2, "WBC": 1, "HGB": 1, "HCT": 1, "MCV": 1, "K": 1, "CA": 1}

# patient -> (sex, dates, per-visit overrides as {analyte: [values per visit]} or drift)
PATIENTS = {
    # F: glucose creeping up across visits, otherwise steady
    "SYNTH-A": ("F", ["2025-01-14", "2025-04-15", "2025-07-15", "2025-10-14", "2026-01-13"],
                {"GLU": [86, 92, 98, 104, 111], "HGB": [13.4] * 5, "HCT": [40.0] * 5, "RBC": [4.5] * 5,
                 "CREAT": [0.8] * 5}),
    # M: hemoglobin drifting down below range, creatinine edging up
    "SYNTH-B": ("M", ["2025-02-03", "2025-05-05", "2025-08-04", "2025-11-03", "2026-02-02"],
                {"HGB": [15.2, 14.4, 13.6, 13.0, 12.4], "HCT": [46, 44, 41.5, 39.5, 37.5],
                 "RBC": [5.1, 4.9, 4.6, 4.4, 4.2], "MCV": [88, 86, 83, 80, 78], "CREAT": [1.0, 1.1, 1.2, 1.3, 1.4]}),
    # F: stable with one potassium excursion at visit 3
    "SYNTH-C": ("F", ["2025-03-10", "2025-09-08", "2026-03-09", "2026-09-07"],
                {"K": [4.1, 4.4, 5.4, 4.3], "HGB": [13.2] * 4, "HCT": [39.0] * 4, "RBC": [4.4] * 4,
                 "CREAT": [0.8] * 4}),
}


def main() -> None:
    rng = random.Random(20260101)
    rows = []
    for pid, (sex, dates, over) in PATIENTS.items():
        for i, d in enumerate(dates):
            for code, base in BASE.items():
                v = over[code][i] if code in over else base + rng.gauss(0, NOISE[code]) * 0.5
                if code in over:
                    v += rng.gauss(0, NOISE[code]) * 0.15
                rows.append((pid, sex, d, code, f"{v:.{DIGITS.get(code, 0)}f}"))
    with OUT.open("w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh, lineterminator="\n")
        w.writerow(["patient_id", "sex", "visit_date", "analyte", "value"])
        w.writerows(rows)
    print(f"wrote {len(rows)} rows -> {OUT}")


if __name__ == "__main__":
    main()

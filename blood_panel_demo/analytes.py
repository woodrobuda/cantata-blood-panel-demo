# Copyright 2026 Roy Woods
# SPDX-License-Identifier: Apache-2.0
"""Analyte catalogue with *illustrative* adult reference ranges.

Real reference ranges differ by laboratory, method, age, sex and population.
These numbers are typical textbook-style values chosen for a teaching demo.
"""
from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Analyte:
    code: str
    name: str
    unit: str
    group: str
    low: float
    high: float
    low_f: float | None = None   # sex-specific overrides (F); default = low/high
    high_f: float | None = None
    derived: bool = False
    decimals: int = 1

    def range_for(self, sex: str) -> tuple[float, float]:
        if sex == "F" and self.low_f is not None and self.high_f is not None:
            return self.low_f, self.high_f
        return self.low, self.high

    @property
    def sex_specific(self) -> bool:
        return self.low_f is not None


_A = Analyte
ANALYTES: dict[str, Analyte] = {a.code: a for a in (
    # CBC
    _A("WBC", "White blood cells", "10^3/uL", "CBC", 4.5, 11.0),
    _A("RBC", "Red blood cells", "10^6/uL", "CBC", 4.5, 5.9, 4.1, 5.1, decimals=2),
    _A("HGB", "Hemoglobin", "g/dL", "CBC", 13.5, 17.5, 12.0, 15.5),
    _A("HCT", "Hematocrit", "%", "CBC", 41.0, 53.0, 36.0, 46.0),
    _A("MCV", "Mean corpuscular volume", "fL", "CBC", 80.0, 100.0),
    _A("PLT", "Platelets", "10^3/uL", "CBC", 150.0, 400.0, decimals=0),
    # Basic metabolic
    _A("NA", "Sodium", "mmol/L", "Metabolic", 136.0, 145.0, decimals=0),
    _A("K", "Potassium", "mmol/L", "Metabolic", 3.5, 5.0),
    _A("CL", "Chloride", "mmol/L", "Metabolic", 98.0, 107.0, decimals=0),
    _A("CO2", "Bicarbonate (CO2)", "mmol/L", "Metabolic", 22.0, 29.0, decimals=0),
    _A("BUN", "Blood urea nitrogen", "mg/dL", "Metabolic", 7.0, 20.0, decimals=0),
    _A("CREAT", "Creatinine", "mg/dL", "Metabolic", 0.7, 1.3, 0.6, 1.1, decimals=2),
    _A("GLU", "Glucose (fasting)", "mg/dL", "Metabolic", 70.0, 99.0, decimals=0),
    _A("CA", "Calcium", "mg/dL", "Metabolic", 8.5, 10.2),
    # Liver enzymes
    _A("ALT", "Alanine aminotransferase", "U/L", "Liver enzymes", 7.0, 55.0, decimals=0),
    _A("AST", "Aspartate aminotransferase", "U/L", "Liver enzymes", 8.0, 48.0, decimals=0),
    # Derived by the `lderived` glyph
    _A("AGAP", "Anion gap (Na - Cl - CO2)", "mmol/L", "Derived", 4.0, 12.0, derived=True, decimals=0),
    _A("BUNCR", "BUN : creatinine ratio", "ratio", "Derived", 10.0, 20.0, derived=True),
)}

MEASURED = tuple(c for c, a in ANALYTES.items() if not a.derived)
SEXES = ("F", "M")
# Plausibility bounds for input validation (reject typos / garbage, not a clinical statement).
MAX_VALUE = 100000.0

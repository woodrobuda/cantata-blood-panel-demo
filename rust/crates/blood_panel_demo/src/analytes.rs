// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//! Analyte catalogue with *illustrative* adult reference ranges.
//!
//! Real reference ranges differ by laboratory, method, age, sex and population.
//! These numbers are typical textbook-style values chosen for a teaching demo.

use indexmap::IndexMap;
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct Analyte {
    pub code: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
    pub group: &'static str,
    pub low: f64,
    pub high: f64,
    pub low_f: Option<f64>,
    pub high_f: Option<f64>,
    pub derived: bool,
    pub decimals: usize,
}

impl Analyte {
    pub fn range_for(&self, sex: &str) -> (f64, f64) {
        if sex == "F" {
            if let (Some(lo), Some(hi)) = (self.low_f, self.high_f) {
                return (lo, hi);
            }
        }
        (self.low, self.high)
    }

    pub fn sex_specific(&self) -> bool {
        self.low_f.is_some()
    }
}

#[allow(clippy::too_many_arguments)]
const fn a(
    code: &'static str,
    name: &'static str,
    unit: &'static str,
    group: &'static str,
    low: f64,
    high: f64,
    low_f: Option<f64>,
    high_f: Option<f64>,
    derived: bool,
    decimals: usize,
) -> Analyte {
    Analyte {
        code,
        name,
        unit,
        group,
        low,
        high,
        low_f,
        high_f,
        derived,
        decimals,
    }
}

fn catalog() -> IndexMap<&'static str, Analyte> {
    let rows = [
        a(
            "WBC",
            "White blood cells",
            "10^3/uL",
            "CBC",
            4.5,
            11.0,
            None,
            None,
            false,
            1,
        ),
        a(
            "RBC",
            "Red blood cells",
            "10^6/uL",
            "CBC",
            4.5,
            5.9,
            Some(4.1),
            Some(5.1),
            false,
            2,
        ),
        a(
            "HGB",
            "Hemoglobin",
            "g/dL",
            "CBC",
            13.5,
            17.5,
            Some(12.0),
            Some(15.5),
            false,
            1,
        ),
        a(
            "HCT",
            "Hematocrit",
            "%",
            "CBC",
            41.0,
            53.0,
            Some(36.0),
            Some(46.0),
            false,
            1,
        ),
        a(
            "MCV",
            "Mean corpuscular volume",
            "fL",
            "CBC",
            80.0,
            100.0,
            None,
            None,
            false,
            1,
        ),
        a(
            "PLT",
            "Platelets",
            "10^3/uL",
            "CBC",
            150.0,
            400.0,
            None,
            None,
            false,
            0,
        ),
        a(
            "NA",
            "Sodium",
            "mmol/L",
            "Metabolic",
            136.0,
            145.0,
            None,
            None,
            false,
            0,
        ),
        a(
            "K",
            "Potassium",
            "mmol/L",
            "Metabolic",
            3.5,
            5.0,
            None,
            None,
            false,
            1,
        ),
        a(
            "CL",
            "Chloride",
            "mmol/L",
            "Metabolic",
            98.0,
            107.0,
            None,
            None,
            false,
            0,
        ),
        a(
            "CO2",
            "Bicarbonate (CO2)",
            "mmol/L",
            "Metabolic",
            22.0,
            29.0,
            None,
            None,
            false,
            0,
        ),
        a(
            "BUN",
            "Blood urea nitrogen",
            "mg/dL",
            "Metabolic",
            7.0,
            20.0,
            None,
            None,
            false,
            0,
        ),
        a(
            "CREAT",
            "Creatinine",
            "mg/dL",
            "Metabolic",
            0.7,
            1.3,
            Some(0.6),
            Some(1.1),
            false,
            2,
        ),
        a(
            "GLU",
            "Glucose (fasting)",
            "mg/dL",
            "Metabolic",
            70.0,
            99.0,
            None,
            None,
            false,
            0,
        ),
        a(
            "CA",
            "Calcium",
            "mg/dL",
            "Metabolic",
            8.5,
            10.2,
            None,
            None,
            false,
            1,
        ),
        a(
            "ALT",
            "Alanine aminotransferase",
            "U/L",
            "Liver enzymes",
            7.0,
            55.0,
            None,
            None,
            false,
            0,
        ),
        a(
            "AST",
            "Aspartate aminotransferase",
            "U/L",
            "Liver enzymes",
            8.0,
            48.0,
            None,
            None,
            false,
            0,
        ),
        a(
            "AGAP",
            "Anion gap (Na - Cl - CO2)",
            "mmol/L",
            "Derived",
            4.0,
            12.0,
            None,
            None,
            true,
            0,
        ),
        a(
            "BUNCR",
            "BUN : creatinine ratio",
            "ratio",
            "Derived",
            10.0,
            20.0,
            None,
            None,
            true,
            1,
        ),
    ];
    let mut map = IndexMap::new();
    for row in rows {
        map.insert(row.code, row);
    }
    map
}

pub fn analytes() -> &'static IndexMap<&'static str, Analyte> {
    static CATALOG: OnceLock<IndexMap<&'static str, Analyte>> = OnceLock::new();
    CATALOG.get_or_init(catalog)
}

pub fn analyte(code: &str) -> Option<&'static Analyte> {
    analytes().get(code)
}

pub const MEASURED: &[&str] = &[
    "WBC", "RBC", "HGB", "HCT", "MCV", "PLT", "NA", "K", "CL", "CO2", "BUN", "CREAT", "GLU", "CA",
    "ALT", "AST",
];
pub const SEXES: &[&str] = &["F", "M"];
pub const MAX_VALUE: f64 = 100000.0;

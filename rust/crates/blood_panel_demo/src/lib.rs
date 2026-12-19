// Copyright 2026 Roy Woods
// SPDX-License-Identifier: Apache-2.0
//
//! Educational synthetic blood-panel visualisation on Cantata glyphs.
//!
//! NOT MEDICAL ADVICE. Synthetic data only. Not for diagnosis, treatment or any
//! clinical decision. Translation of the Python package `blood_panel_demo`.

#![forbid(unsafe_code)]

pub mod analytes;
pub mod fmtutil;
pub mod glyphs;
pub mod panels;
pub mod report;
pub mod runtime;
pub mod server;
pub mod workspace;

pub const VERSION: &str = "0.1.0";

pub const DISCLAIMER: &str = "NOT MEDICAL ADVICE. This is an educational software demo that uses entirely synthetic (made-up) lab values and illustrative reference ranges. It does not diagnose, screen for or treat anything. Do not enter real patient data. Talk to a qualified clinician about real lab results.";

pub use analytes::{analyte, analytes, Analyte, MEASURED, SEXES};
pub use panels::{load_panels, Visit};
pub use runtime::PanelPipeline;

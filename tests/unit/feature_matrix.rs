#![cfg(feature = "std")]

use std::io::Cursor;

use anyhow::Result;
use wasdon::core::feature_matrix::{
    self, FeatureCategory, FeatureMatrixEntry, FeatureStatus, InstructionLoweringPlan,
    WasmFeatureMatrix,
};
use wasdon::core::feature_matrix::io;

#[test]
fn default_matrix_serializes_and_round_trips() -> Result<()> {
    let matrix = WasmFeatureMatrix::default_governance_matrix()?;
    let json = io::serialize_pretty(&matrix)?;
    let round_trip =
        io::deserialize_from_reader(Cursor::new(json.as_bytes()))?;

    assert_eq!(matrix, round_trip);

    Ok(())
}

#[test]
fn implemented_features_require_fixture_enforcement() {
    let mut matrix = WasmFeatureMatrix::new();
    matrix
        .add_entry(
            FeatureMatrixEntry::new("i32.const", FeatureCategory::Numeric, FeatureStatus::Implemented)
                .with_minimum_version("0.2.0"),
        )
        .unwrap();

    // No lowering plan with fixtures, so validation should fail.
    assert!(matrix.validate().is_err());

    let mut plan = InstructionLoweringPlan::new("numeric-const");
    plan.features = vec!["i32.const".to_string()];
    plan.test_fixtures = vec!["tests/fixtures/numeric_const.wasm".to_string()];
    matrix.add_lowering_plan(plan).unwrap();

    assert!(matrix.validate().is_ok());
}

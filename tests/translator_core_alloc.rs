//! Integration test for core/alloc translation
//!
//! Tests that the translator can handle minimal core/alloc modules
//! and produce deterministic output matching the golden reference.

mod integration;

use integration::{assert_uasm_eq, uasm_golden_dir, wasm_fixtures_dir};
use std::fs;

use wasdon::{
    core::{
        compatibility::ReportStatus,
        translation_run::{ExecutionMode, TranslationRun},
        InterpretableAs,
    },
    wasm::parser::{WasmEntry, WasmParser},
};

#[test]
#[ignore] // WAT files need to be compiled to WASM binary first (use wat2wasm tool)
fn test_translate_core_alloc_minimal_wat() {
    // Note: This test requires WAT->WASM compilation support
    // WAT files are text format and need to be converted to binary WASM first
    // Use the wat2wasm tool from wabt to convert:
    // wat2wasm core_alloc_minimal.wat -o core_alloc_minimal.wasm

    // Load the WAT fixture
    let input_path = wasm_fixtures_dir().join("core_alloc_minimal.wat");
    let wasm_bytes = fs::read(&input_path).expect("Failed to read core_alloc_minimal.wat");

    // Initialize translation run
    let mut run = TranslationRun::new("test-core-alloc-wat".into(), ExecutionMode::Text);
    run.start_processing();

    // Parse WASM
    let wasm_entry = WasmEntry::new(&wasm_bytes, 0);
    let mut parser = WasmParser::from(wasm_entry);

    let parsed_data = parser.parse_all().expect("Failed to parse WASM");

    // Translate to Udon assembly
    let uasm: wasdon::udon::uasm::Uasm =
        parsed_data.try_into().expect("Failed to translate to Udon");

    // Serialize to string
    let output = uasm.to_string();

    // Load golden reference
    let golden_path = uasm_golden_dir().join("core_alloc_minimal.uasm");
    let expected = fs::read_to_string(&golden_path).expect("Failed to read golden reference");

    // Assert output matches golden
    assert_uasm_eq(&expected, &output, "core_alloc_minimal");

    run.mark_success();
}

#[test]
fn test_translate_core_alloc_minimal_wasm() {
    // Load the WASM binary fixture
    let input_path = wasm_fixtures_dir().join("core_alloc_minimal.wasm");
    let wasm_bytes = fs::read(&input_path).expect("Failed to read core_alloc_minimal.wasm");

    // Initialize translation run
    let mut run = TranslationRun::new("test-core-alloc-wasm".into(), ExecutionMode::Binary);
    run.start_processing();

    // Parse WASM
    let wasm_entry = WasmEntry::new(&wasm_bytes, 0);
    let mut parser = WasmParser::from(wasm_entry);

    let parsed_data = parser.parse_all().expect("Failed to parse WASM");

    // Translate to Udon assembly
    let uasm: wasdon::udon::uasm::Uasm =
        parsed_data.try_into().expect("Failed to translate to Udon");

    // Serialize to string
    let output = uasm.to_string();

    // Load golden reference
    let golden_path = uasm_golden_dir().join("core_alloc_minimal.uasm");
    let expected = fs::read_to_string(&golden_path).expect("Failed to read golden reference");

    // Assert output matches golden
    assert_uasm_eq(&expected, &output, "core_alloc_minimal");

    run.mark_success();
}

#[test]
fn test_core_alloc_fixtures_exist() {
    // Verify test fixtures are present
    let wat_path = wasm_fixtures_dir().join("core_alloc_minimal.wat");
    let wasm_path = wasm_fixtures_dir().join("core_alloc_minimal.wasm");
    let golden_path = uasm_golden_dir().join("core_alloc_minimal.uasm");

    assert!(wat_path.exists(), "core_alloc_minimal.wat should exist");
    assert!(wasm_path.exists(), "core_alloc_minimal.wasm should exist");
    assert!(golden_path.exists(), "core_alloc_minimal.uasm should exist");
}

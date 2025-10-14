use std::{
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    time::Instant,
};

use wasdon::{
    core::{
        compatibility::{CompatibilityReport, ReportStatus},
        translation_run::{ExecutionMode, TranslationRun},
    },
    udon::uasm::Uasm,
};

fn main() -> anyhow::Result<()> {
    #[cfg(feature = "std")]
    drop(env_logger::try_init());

    let start_time = Instant::now();

    log::info!("Starting translator");

    let args = std::env::args().collect::<Vec<_>>();

    let input_wasm = args
        .get(1)
        .ok_or_else(|| anyhow::anyhow!("No input file specified"))?;

    // Parse --output flag if present
    let output_path: Option<PathBuf> =
        if let Some(idx) = args.iter().position(|arg| arg == "--output") {
            args.get(idx + 1).map(|s| PathBuf::from(s))
        } else {
            None
        };

    // Detect execution mode from file extension
    let execution_mode = if input_wasm.ends_with(".wat") {
        ExecutionMode::Text
    } else {
        ExecutionMode::Binary
    };

    // Generate a simple run ID based on timestamp
    let run_id = format!("run-{}", start_time.elapsed().as_micros());

    // Initialize translation run
    let mut translation_run = TranslationRun::new(run_id.clone(), execution_mode);
    translation_run.start_processing();

    log::info!("Translation run ID: {}", run_id);
    log::info!("Execution mode: {:?}", execution_mode);

    // Read input file
    let mut wasm = Vec::new();
    File::open(input_wasm)
        .map_err(|e| anyhow::anyhow!("Failed to open input file: {}", e))?
        .read_to_end(&mut wasm)
        .map_err(|e| anyhow::anyhow!("Failed to read input file: {}", e))?;

    let wasm_entry = wasdon::wasm::parser::WasmEntry::new(wasm.as_slice(), 0);
    let mut wasm_parser = wasdon::wasm::parser::WasmParser::from(wasm_entry);

    log::info!("data: {:x?}", &wasm);
    log::info!("data size: {:?}", &wasm.len());

    // Parse and translate
    let result = (|| {
        let parsed_data = wasm_parser
            .parse_all()
            .map_err(|e| anyhow::anyhow!("Failed to parse wasm file: {}", e))?;

        log::info!("{:?}", &parsed_data);

        // Use the new API to get both Uasm and imports
        let (uasm, imports) = wasdon::core::wasm2uasm::translate_with_imports(&parsed_data)?;

        log::info!("Uasm generated with {} imports", imports.len());

        let uasm_string = uasm.to_string();

        // Write to file if --output specified, otherwise print to stdout
        if let Some(path) = &output_path {
            let mut file = File::create(path)
                .map_err(|e| anyhow::anyhow!("Failed to create output file: {}", e))?;
            file.write_all(uasm_string.as_bytes())
                .map_err(|e| anyhow::anyhow!("Failed to write output file: {}", e))?;
            log::info!("Output written to: {}", path.display());
        } else {
            // Print the generated UASM to stdout
            println!("{}", uasm_string);
        }

        Ok::<_, anyhow::Error>(imports)
    })();

    // Record timing
    let elapsed_ms = start_time.elapsed().as_millis() as u64;
    translation_run.record_timing(elapsed_ms);

    // Create compatibility report
    let mut report = match result {
        Ok(imports) => {
            translation_run.mark_success();
            let mut report = CompatibilityReport::new(ReportStatus::Success, elapsed_ms);

            // Add output path to the report if specified
            if let Some(path) = &output_path {
                report.add_output("uasm".to_string(), path.display().to_string());
            }

            // Process imports for WASI detection and reporting
            for (module_name, function_name) in imports {
                // Add to imports summary
                report.add_import(module_name.clone(), function_name.clone());

                // Detect WASI imports
                if module_name.starts_with("wasi_") || module_name == "wasi" {
                    report.add_wasi_import(format!("{}::{}", module_name, function_name));
                }
            }

            report
        }
        Err(e) => {
            // For now, treat all errors as validation failures
            // Later we'll distinguish between validation and internal errors
            translation_run.mark_validation_failure();
            let mut report = CompatibilityReport::new(ReportStatus::ValidationFailure, elapsed_ms);
            report.add_unsupported_feature(format!("Parse error: {}", e));
            report
        }
    };

    report.validate();
    translation_run.finalize();

    // Print compatibility report
    eprintln!("{}", report.format_report());

    // Exit with appropriate code
    std::process::exit(translation_run.exit_code.into())
}

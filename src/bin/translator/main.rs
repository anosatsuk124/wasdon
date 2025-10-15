use std::{
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::anyhow;
use wasdon::core::{
    compatibility::{CompatibilityReport, ReportStatus},
    feature_matrix,
    feature_profile::FeatureProfile,
    translation_run::{ExecutionMode, TranslationRun},
    wasi::WasiPolicy,
    wasm2uasm,
};

#[cfg(feature = "std")]
use wasdon::core::feature_matrix::io as feature_matrix_io;

struct CliOptions {
    input: Option<String>,
    output: Option<PathBuf>,
    emit_feature_matrix: Option<PathBuf>,
    feature_profile: FeatureProfile,
    wasi_policy: WasiPolicy,
}

impl CliOptions {
    fn parse<I>(args: I) -> anyhow::Result<Self>
    where
        I: IntoIterator<Item = String>,
    {
        let mut input = None;
        let mut output = None;
        let mut emit_feature_matrix = None;
        let mut feature_profile = FeatureProfile::default();
        let mut wasi_policy = WasiPolicy::default();

        let mut iter = args.into_iter();
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--output" => {
                    let path = iter
                        .next()
                        .ok_or_else(|| anyhow!("`--output` flag requires a path argument"))?;
                    output = Some(PathBuf::from(path));
                }
                "--emit-feature-matrix" => {
                    let path = iter
                        .next()
                        .ok_or_else(|| anyhow!("`--emit-feature-matrix` flag requires a path"))?;
                    emit_feature_matrix = Some(PathBuf::from(path));
                }
                "--feature-profile" => {
                    let value = iter
                        .next()
                        .ok_or_else(|| anyhow!("`--feature-profile` flag requires a value"))?;
                    feature_profile = value
                        .parse::<FeatureProfile>()
                        .map_err(|e| anyhow!("Failed to parse --feature-profile: {}", e))?;
                }
                "--wasi-policy" => {
                    let value = iter
                        .next()
                        .ok_or_else(|| anyhow!("`--wasi-policy` flag requires a value"))?;
                    wasi_policy = WasiPolicy::from_str(&value)
                        .ok_or_else(|| anyhow!("Invalid --wasi-policy value: {}", value))?;
                }
                "--help" | "-h" => {
                    return Err(anyhow!(
                        "Usage: wasdon [OPTIONS] <input.wasm>\n\n  --output <PATH>\n  --emit-feature-matrix <PATH>\n  --feature-profile <mvp|numeric|control_flow|full>\n  --wasi-policy <none|minimal>"
                    ));
                }
                flag if flag.starts_with("--") => {
                    return Err(anyhow!("Unknown flag `{}`", flag));
                }
                path => {
                    if input.is_some() {
                        return Err(anyhow!(
                            "Multiple input files provided (`{}`); only one input is supported",
                            path
                        ));
                    }
                    input = Some(path.to_string());
                }
            }
        }

        Ok(Self {
            input,
            output,
            emit_feature_matrix,
            feature_profile,
            wasi_policy,
        })
    }
}

fn main() -> anyhow::Result<()> {
    #[cfg(feature = "std")]
    drop(env_logger::try_init());

    let cli = CliOptions::parse(std::env::args().skip(1))?;

    if let Some(path) = &cli.emit_feature_matrix {
        let matrix = feature_matrix::WasmFeatureMatrix::default_governance_matrix()?;

        #[cfg(feature = "std")]
        {
            feature_matrix_io::write_matrix_to_path(&matrix, path)?;
            log::info!("Feature matrix written to {}", path.display());
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = matrix;
            let _ = path;
            anyhow::bail!("feature matrix export requires compiling with the `std` feature");
        }

        if cli.input.is_none() {
            return Ok(());
        }
    }

    let exit_code = run_translation(&cli)?;
    std::process::exit(exit_code);
}

fn run_translation(cli: &CliOptions) -> anyhow::Result<i32> {
    let input_wasm = cli
        .input
        .as_ref()
        .ok_or_else(|| anyhow!("No input file specified"))?;

    log::info!("Starting translator");

    let start_time = Instant::now();
    let run_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros()
        .to_string();
    let run_id = format!("run-{}", run_id);

    let execution_mode = if input_wasm.ends_with(".wat") {
        ExecutionMode::Text
    } else {
        ExecutionMode::Binary
    };

    let mut translation_run = TranslationRun::new(run_id.clone(), execution_mode);
    translation_run.start_processing();

    log::info!("Translation run ID: {}", run_id);
    log::info!("Execution mode: {:?}", execution_mode);

    let mut wasm = Vec::new();
    File::open(input_wasm)
        .map_err(|err| anyhow!("Failed to open input file {}: {}", input_wasm, err))?
        .read_to_end(&mut wasm)
        .map_err(|err| anyhow!("Failed to read input file {}: {}", input_wasm, err))?;

    let wasm_entry = wasdon::wasm::parser::WasmEntry::new(wasm.as_slice(), 0);
    let mut wasm_parser = wasdon::wasm::parser::WasmParser::from(wasm_entry);

    log::info!("data size: {:?}", &wasm.len());

    let result = (|| {
        let parsed_data = wasm_parser
            .parse_all()
            .map_err(|e| anyhow!("Failed to parse wasm file: {}", e))?;

        log::info!("parsed payload ready");

        let options = wasm2uasm::TranslationOptions {
            feature_profile: cli.feature_profile,
            wasi_policy: cli.wasi_policy,
        };
        let (uasm, imports) = wasm2uasm::translate_with_options(&parsed_data, &options)?;

        log::info!("Uasm generated with {} imports", imports.len());

        let uasm_string = uasm.to_string();

        if let Some(path) = &cli.output {
            let mut file = File::create(path).map_err(|err| {
                anyhow!("Failed to create output file {}: {}", path.display(), err)
            })?;
            file.write_all(uasm_string.as_bytes()).map_err(|err| {
                anyhow!("Failed to write output file {}: {}", path.display(), err)
            })?;
            log::info!("Output written to: {}", path.display());
        } else {
            println!("{}", uasm_string);
        }

        Ok::<_, anyhow::Error>(imports)
    })();

    let elapsed_ms = start_time.elapsed().as_millis() as u64;
    translation_run.record_timing(elapsed_ms);

    let mut report = match result {
        Ok(imports) => {
            translation_run.mark_success();
            let mut report = CompatibilityReport::new(ReportStatus::Success, elapsed_ms);

            if let Some(path) = &cli.output {
                report.add_output("uasm".to_string(), path.display().to_string());
            }

            for (module_name, function_name) in imports {
                report.add_import(module_name.clone(), function_name.clone());

                if module_name.starts_with("wasi_") || module_name == "wasi" {
                    report.add_wasi_import(format!("{}::{}", module_name, function_name));
                }
            }

            report
        }
        Err(e) => {
            translation_run.mark_validation_failure();
            let mut report = CompatibilityReport::new(ReportStatus::ValidationFailure, elapsed_ms);
            report.add_unsupported_feature(format!("Parse error: {}", e));
            report
        }
    };

    report.validate();
    translation_run.finalize();

    eprintln!("{}", report.format_report());

    Ok(translation_run.exit_code.into())
}

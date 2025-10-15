#[cfg(feature = "std")]
pub mod io;

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use anyhow::{anyhow, bail, ensure};
use hashbrown::HashSet;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureCategory {
    Numeric,
    Memory,
    Table,
    Control,
    ReferenceTypes,
    Simd,
    ExceptionHandling,
    Module,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureStatus {
    Unsupported,
    Planned,
    Implemented,
    Stubbed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeatureMatrixEntry {
    pub feature_id: String,
    pub category: FeatureCategory,
    pub status: FeatureStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimum_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeatureProfile {
    pub name: String,
    #[serde(default)]
    pub features: Vec<String>,
}

impl FeatureMatrixEntry {
    pub fn new(
        feature_id: impl Into<String>,
        category: FeatureCategory,
        status: FeatureStatus,
    ) -> Self {
        Self {
            feature_id: feature_id.into(),
            category,
            status,
            minimum_version: None,
            notes: None,
        }
    }

    pub fn with_minimum_version(mut self, version: impl Into<String>) -> Self {
        self.minimum_version = Some(version.into());
        self
    }

    pub fn with_notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = Some(notes.into());
        self
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            !self.feature_id.trim().is_empty(),
            "feature_id cannot be empty"
        );

        if self.status != FeatureStatus::Unsupported {
            ensure!(
                self.minimum_version.is_some(),
                "feature '{}' status {:?} requires minimum_version",
                self.feature_id,
                self.status
            );
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchmarkMetric {
    WallTime,
    Allocations,
    BytesEmitted,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchmarkProfile {
    pub profile_id: String,
    pub workload: String,
    pub metric: BenchmarkMetric,
    pub threshold: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_recorded: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl BenchmarkProfile {
    pub fn new(
        profile_id: impl Into<String>,
        workload: impl Into<String>,
        metric: BenchmarkMetric,
        threshold: f32,
    ) -> Self {
        Self {
            profile_id: profile_id.into(),
            workload: workload.into(),
            metric,
            threshold,
            last_recorded: None,
            notes: None,
        }
    }

    pub fn with_notes(mut self, notes: impl Into<String>) -> Self {
        self.notes = Some(notes.into());
        self
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure!(
            self.threshold <= 10.0,
            "benchmark '{}' has threshold {:.2} (>10%)",
            self.profile_id,
            self.threshold
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct InstructionLoweringPlan {
    pub plan_id: String,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub udon_primitives: Vec<String>,
    #[serde(default)]
    pub preconditions: Vec<String>,
    #[serde(default)]
    pub postconditions: Vec<String>,
    #[serde(default)]
    pub test_fixtures: Vec<String>,
}

impl InstructionLoweringPlan {
    pub fn new(plan_id: impl Into<String>) -> Self {
        Self {
            plan_id: plan_id.into(),
            ..Self::default()
        }
    }

    fn validate(&self, feature_ids: &HashSet<String>) -> anyhow::Result<()> {
        ensure!(
            !self.plan_id.trim().is_empty(),
            "instruction plan id cannot be empty"
        );

        for feature in &self.features {
            ensure!(
                feature_ids.contains(feature),
                "plan '{}' references unknown feature '{}'",
                self.plan_id,
                feature
            );
        }

        if !self.features.is_empty() {
            ensure!(
                !self.test_fixtures.is_empty(),
                "plan '{}' covering {:?} must declare test fixtures",
                self.plan_id,
                self.features
            );
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct WasmFeatureMatrix {
    #[serde(default)]
    pub entries: Vec<FeatureMatrixEntry>,
    #[serde(default)]
    pub lowering_plans: Vec<InstructionLoweringPlan>,
    #[serde(default)]
    pub benchmarks: Vec<BenchmarkProfile>,
    #[serde(default)]
    pub profiles: Vec<FeatureProfile>,
}

impl WasmFeatureMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[FeatureMatrixEntry] {
        &self.entries
    }

    pub fn lowering_plans(&self) -> &[InstructionLoweringPlan] {
        &self.lowering_plans
    }

    pub fn benchmarks(&self) -> &[BenchmarkProfile] {
        &self.benchmarks
    }

    pub fn add_entry(&mut self, entry: FeatureMatrixEntry) -> anyhow::Result<()> {
        if self
            .entries
            .iter()
            .any(|existing| existing.feature_id == entry.feature_id)
        {
            bail!(
                "feature '{}' already registered in matrix",
                entry.feature_id
            );
        }
        self.entries.push(entry);
        Ok(())
    }

    pub fn add_lowering_plan(&mut self, plan: InstructionLoweringPlan) -> anyhow::Result<()> {
        if self
            .lowering_plans
            .iter()
            .any(|existing| existing.plan_id == plan.plan_id)
        {
            bail!("plan '{}' already registered", plan.plan_id);
        }
        self.lowering_plans.push(plan);
        Ok(())
    }

    pub fn add_benchmark(&mut self, benchmark: BenchmarkProfile) -> anyhow::Result<()> {
        if self
            .benchmarks
            .iter()
            .any(|existing| existing.profile_id == benchmark.profile_id)
        {
            bail!("benchmark '{}' already registered", benchmark.profile_id);
        }
        self.benchmarks.push(benchmark);
        Ok(())
    }

    pub fn add_profile(&mut self, profile: FeatureProfile) -> anyhow::Result<()> {
        if self
            .profiles
            .iter()
            .any(|existing| existing.name == profile.name)
        {
            bail!("profile '{}' already registered", profile.name);
        }
        self.profiles.push(profile);
        Ok(())
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        let mut feature_ids = HashSet::new();
        for entry in &self.entries {
            entry.validate()?;
            ensure!(
                feature_ids.insert(entry.feature_id.clone()),
                "feature '{}' defined multiple times",
                entry.feature_id
            );
        }

        for plan in &self.lowering_plans {
            plan.validate(&feature_ids)?;
        }

        for benchmark in &self.benchmarks {
            benchmark.validate()?;
        }

        for entry in &self.entries {
            if entry.status == FeatureStatus::Implemented {
                let has_plan_with_fixture = self.lowering_plans.iter().any(|plan| {
                    plan.features
                        .iter()
                        .any(|feature| feature == &entry.feature_id)
                        && !plan.test_fixtures.is_empty()
                });
                ensure!(
                    has_plan_with_fixture,
                    "feature '{}' marked implemented without an enforcing plan + fixtures",
                    entry.feature_id
                );
            }
        }

        Ok(())
    }

    pub fn default_governance_matrix() -> anyhow::Result<Self> {
        let mut matrix = WasmFeatureMatrix::new();

        matrix.add_entry(
            FeatureMatrixEntry::new(
                "module.memory",
                FeatureCategory::Module,
                FeatureStatus::Planned,
            )
            .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new(
                "module.global.mutable",
                FeatureCategory::Module,
                FeatureStatus::Planned,
            )
            .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new(
                "module.export.func",
                FeatureCategory::Module,
                FeatureStatus::Planned,
            )
            .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new(
                "i32.const",
                FeatureCategory::Numeric,
                FeatureStatus::Planned,
            )
            .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new(
                "global.get",
                FeatureCategory::Control,
                FeatureStatus::Planned,
            )
            .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new(
                "global.set",
                FeatureCategory::Control,
                FeatureStatus::Planned,
            )
            .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new("i32.store", FeatureCategory::Memory, FeatureStatus::Planned)
                .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new("i32.load", FeatureCategory::Memory, FeatureStatus::Planned)
                .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new("return", FeatureCategory::Control, FeatureStatus::Planned)
                .with_minimum_version("0.2.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new(
                "wasi_snapshot_preview1.fd_write",
                FeatureCategory::Module,
                FeatureStatus::Planned,
            )
            .with_minimum_version("0.3.0"),
        )?;
        matrix.add_entry(
            FeatureMatrixEntry::new(
                "wasi_snapshot_preview1.proc_exit",
                FeatureCategory::Module,
                FeatureStatus::Planned,
            )
            .with_minimum_version("0.3.0"),
        )?;

        let mut plan = InstructionLoweringPlan::new("linear-memory-baseline");
        plan.features = vec![
            "module.memory".to_string(),
            "module.global.mutable".to_string(),
            "module.export.func".to_string(),
            "i32.const".to_string(),
            "global.get".to_string(),
            "i32.store".to_string(),
            "i32.load".to_string(),
            "return".to_string(),
        ];
        plan.udon_primitives = vec!["Push".to_string(), "Extern".to_string(), "Copy".to_string()];
        plan.postconditions =
            vec!["Translator maintains stack pointer invariants for globals".to_string()];
        plan.test_fixtures = vec!["wasm/linear_memory.wasm".to_string()];
        matrix.add_lowering_plan(plan)?;

        matrix.add_benchmark(
            BenchmarkProfile::new(
                "baseline-linear-memory",
                "cargo run --release --bin wasdon -- wasm/linear_memory.wasm --output /tmp/linear_memory.uasm",
                BenchmarkMetric::WallTime,
                10.0,
            )
            .with_notes("Baselines recorded in docs/perf/wasm-wasi-support-baseline.md"),
        )?;

        matrix
            .validate()
            .map_err(|err| anyhow!("default governance matrix failed validation: {}", err))?;

        Ok(matrix)
    }
}

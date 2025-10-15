use core::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureProfile {
    Numeric,
    Mvp,
    ControlFlow,
    Full,
}

impl Default for FeatureProfile {
    fn default() -> Self {
        FeatureProfile::Numeric
    }
}

impl FeatureProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            FeatureProfile::Numeric => "numeric",
            FeatureProfile::Mvp => "mvp",
            FeatureProfile::ControlFlow => "control_flow",
            FeatureProfile::Full => "full",
        }
    }
}

impl FromStr for FeatureProfile {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "numeric" => Ok(FeatureProfile::Numeric),
            "mvp" => Ok(FeatureProfile::Mvp),
            "control_flow" => Ok(FeatureProfile::ControlFlow),
            "full" => Ok(FeatureProfile::Full),
            other => Err(anyhow::anyhow!(
                "Unsupported feature profile `{}` (expected one of: mvp, numeric, control_flow, full)",
                other
            )),
        }
    }
}

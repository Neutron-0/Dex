//! Onboarding Subsystem Root

pub mod diagnostics;
pub mod manager;
pub mod types;

pub use diagnostics::EnvironmentInspector;
pub use manager::OnboardingManager;
pub use types::{EnvironmentReport, OnboardingStatus, PreflightCheck, PreflightReport, PreflightStatus};

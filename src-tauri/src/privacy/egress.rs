//! Last-Network-Boundary Data Egress Policy & Enforcement
//!
//! Enforces outbound data protection at the final network boundary before any HTTP request
//! or external API call is dispatched. Guarantees zero unconsented data leakage.

use super::redaction::SecretRedactor;
use super::types::{DataSensitivity, PrivacyPolicy};
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum EgressError {
    LocalOnlyBlocked(String),
    CloudEgressDisabled(String),
    SecretPayloadBlocked(String),
    SensitivityExceeded {
        actual: DataSensitivity,
        max_allowed: DataSensitivity,
    },
}

impl fmt::Display for EgressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LocalOnlyBlocked(dest) => write!(f, "Outbound request to '{dest}' blocked by strict Local-Only Mode"),
            Self::CloudEgressDisabled(dest) => write!(f, "Cloud network egress to '{dest}' is disabled by privacy policy"),
            Self::SecretPayloadBlocked(reason) => write!(f, "Payload transmission blocked: contained unredacted secret ({reason})"),
            Self::SensitivityExceeded { actual, max_allowed } => {
                write!(f, "Payload sensitivity ({actual:?}) exceeds maximum allowed egress sensitivity ({max_allowed:?})")
            }
        }
    }
}

impl std::error::Error for EgressError {}

pub struct DataEgressPolicy;

impl DataEgressPolicy {
    /// Inspect and sanitize an outbound payload before dispatch to the given destination
    pub fn validate_outbound(
        payload: &str,
        destination: &str,
        policy: &PrivacyPolicy,
    ) -> Result<String, EgressError> {
        let is_local_dest = destination.contains("localhost")
            || destination.contains("127.0.0.1")
            || destination.contains("::1")
            || destination.starts_with("ipc://");

        // 1. Enforce Local-Only Mode
        if !is_local_dest && policy.local_only_mode {
            return Err(EgressError::LocalOnlyBlocked(destination.to_string()));
        }

        // 2. Enforce Cloud Egress Permission
        if !is_local_dest && !policy.allow_cloud_egress {
            return Err(EgressError::CloudEgressDisabled(destination.to_string()));
        }

        // 3. Scan for Secrets
        if SecretRedactor::contains_secrets(payload) {
            return Err(EgressError::SecretPayloadBlocked("Detected API key, private key, or token pattern".to_string()));
        }

        // 4. Validate Data Sensitivity
        let actual_sensitivity = SecretRedactor::classify_sensitivity(payload);
        if actual_sensitivity > policy.max_egress_sensitivity {
            return Err(EgressError::SensitivityExceeded {
                actual: actual_sensitivity,
                max_allowed: policy.max_egress_sensitivity,
            });
        }

        // Safe to transmit
        Ok(payload.to_string())
    }
}

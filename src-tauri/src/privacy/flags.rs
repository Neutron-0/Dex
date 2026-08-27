//! Feature Flags & Safe Dependency Resolution Engine

use super::types::PrivacyPolicy;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FeatureFlags {
    pub voice_enabled: bool,
    pub hands_free_enabled: bool,
    pub agent_monitoring_enabled: bool,
    pub attention_enabled: bool,
    pub timeline_enabled: bool,
    pub cloud_fallback_enabled: bool,
}

impl Default for FeatureFlags {
    fn default() -> Self {
        Self {
            voice_enabled: true,
            hands_free_enabled: false,
            agent_monitoring_enabled: true,
            attention_enabled: true,
            timeline_enabled: true,
            cloud_fallback_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ResolvedCapabilities {
    pub voice_active: bool,
    pub hands_free_active: bool,
    pub agent_monitoring_active: bool,
    pub timeline_active: bool,
    pub attention_active: bool,
    pub cloud_fallback_active: bool,
    pub screen_tools_active: bool,
    pub offline_mode_enforced: bool,
}

pub struct CapabilityResolver;

impl CapabilityResolver {
    /// Resolve effective capabilities and enforce safe feature dependencies against privacy policy
    pub fn resolve(flags: &FeatureFlags, policy: &PrivacyPolicy) -> ResolvedCapabilities {
        // Dependency 1: Voice must be enabled and permitted for voice/dictation to work
        let voice_active = flags.voice_enabled && policy.allow_audio_capture;

        // Dependency 2: Hands-free requires voice_active
        let hands_free_active = voice_active && flags.hands_free_enabled;

        // Dependency 3: Agent monitoring requires policy permission
        let agent_monitoring_active = flags.agent_monitoring_enabled && policy.allow_agent_observation;

        // Dependency 4: Timeline
        let timeline_active = flags.timeline_enabled;

        // Dependency 5: Attention policy requires active timeline
        let attention_active = flags.attention_enabled && timeline_active;

        // Dependency 6: Cloud fallback requires explicit egress permission and non-local-only mode
        let cloud_fallback_active = flags.cloud_fallback_enabled
            && !policy.local_only_mode
            && policy.allow_cloud_egress;

        // Dependency 7: Screen capture tools require policy permission
        let screen_tools_active = policy.allow_screen_capture;

        ResolvedCapabilities {
            voice_active,
            hands_free_active,
            agent_monitoring_active,
            timeline_active,
            attention_active,
            cloud_fallback_active,
            screen_tools_active,
            offline_mode_enforced: policy.local_only_mode,
        }
    }
}

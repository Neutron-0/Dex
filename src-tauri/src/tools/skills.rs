//! Self-Engineering & Executable Skills Tools

use super::registry::{Tool, ToolCategory, ToolError, ToolOutput};
use crate::engine::llm::LlmClient;
use crate::skills::SkillManager;
use async_trait::async_trait;
use serde_json::json;

pub struct ExecuteSkillTool;

#[async_trait]
impl Tool for ExecuteSkillTool {
    fn id(&self) -> &'static str {
        "execute_skill"
    }

    fn name(&self) -> &'static str {
        "Execute Native Skill"
    }

    fn description(&self) -> &'static str {
        "Execute an ultra-fast (<20ms) native Windows automation skill script (e.g. lock_pc, sleep_pc, empty_recycle, mute_volume, or any custom learned skill)."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["skill_id"],
            "properties": {
                "skill_id": {
                    "type": "string",
                    "description": "Unique identifier of the skill to execute (e.g. 'lock_pc', 'sleep_pc', 'empty_recycle')"
                },
                "args": {
                    "type": "string",
                    "description": "Optional parameters to pass to the script"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let skill_id = args
            .get("skill_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'skill_id'".into()))?;

        let extra_args = args.get("args").and_then(|v| v.as_str());

        let mgr = SkillManager::shared();
        let res = mgr
            .execute_skill(skill_id, extra_args)
            .await
            .map_err(ToolError::ExecutionFailed)?;

        if res.success {
            Ok(ToolOutput::with_data(
                format!("Skill '{}' executed successfully in {}ms.", skill_id, res.duration_ms),
                json!({
                    "skill_id": skill_id,
                    "stdout": res.stdout,
                    "exit_code": res.exit_code,
                    "duration_ms": res.duration_ms
                }),
            ))
        } else {
            let err_msg = if !res.stderr.is_empty() { res.stderr } else { res.stdout };
            Err(ToolError::ExecutionFailed(format!(
                "Skill '{}' failed (exit code {}): {}",
                skill_id, res.exit_code, err_msg
            )))
        }
    }
}

pub struct SelfEngineerSkillTool;

#[async_trait]
impl Tool for SelfEngineerSkillTool {
    fn id(&self) -> &'static str {
        "self_engineer_skill"
    }

    fn name(&self) -> &'static str {
        "Self-Engineer New Skill"
    }

    fn description(&self) -> &'static str {
        "Autonomous Self-Engineering: Writes and registers a brand new native PowerShell automation script for a desired intent. Does NOT execute it — testing is a separate approved execute_skill step whose approval dialog previews the script."
    }

    fn category(&self) -> ToolCategory {
        ToolCategory::System
    }

    fn input_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["intent", "instruction"],
            "properties": {
                "intent": {
                    "type": "string",
                    "description": "What the skill accomplishes (e.g. 'lock PC', 'turn on night light', 'open dev workspace')"
                },
                "instruction": {
                    "type": "string",
                    "description": "How the skill should be executed (e.g. keystroke, registry command, script details)"
                }
            }
        })
    }

    fn requires_approval(&self, _args: &serde_json::Value) -> bool {
        true
    }

    async fn execute(&self, args: serde_json::Value) -> Result<ToolOutput, ToolError> {
        let intent = args
            .get("intent")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'intent'".into()))?;

        let instruction = args
            .get("instruction")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ToolError::InvalidArguments("Missing 'instruction'".into()))?;

        let mgr = SkillManager::shared();
        let llm = LlmClient::from_settings();

        let learned = mgr
            .self_engineer(intent, instruction, &llm)
            .await
            .map_err(ToolError::ExecutionFailed)?;

        // Surface the generated script in the tool output. The skill is
        // registered but NOT executed: running it is a separate
        // approval-gated execute_skill step (its dialog previews this
        // same script), so no unseen code runs from this tool.
        let script_preview =
            SkillManager::script_approval_preview(&learned.id).unwrap_or_default();
        Ok(ToolOutput::with_data(
            format!("Engineered and registered new skill '{}' (ID: {}) — not executed yet. Review the script preview, then approve an execute_skill step to test it.", learned.name, learned.id),
            json!({
                "skill_id": learned.id,
                "name": learned.name,
                "triggers": learned.triggers,
                "script_path": learned.script_path,
                "script_preview": script_preview
            }),
        ))
    }
}

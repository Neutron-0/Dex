//! Tools module and default registry constructor

pub mod browser;
pub mod code;
pub mod coding_agent;
pub mod computer;
pub mod computer_use;
pub mod files;
pub mod git;
pub mod hex_tools;
pub mod memory;
pub mod orchestrator;
pub mod registry;
pub mod screen;
pub mod screen_wait;
pub mod som;
pub mod skills;
pub mod system;
pub mod terminal;
pub mod terminal_session;
pub mod text_edit;
pub mod uia;
pub mod vlm;
pub mod web;
pub mod window_wait;
pub mod windows;

use std::sync::Arc;
pub use registry::{Tool, ToolCategory, ToolDefinition, ToolError, ToolOutput, ToolRegistry};

pub fn create_default_tool_registry() -> ToolRegistry {
    let mut reg = ToolRegistry::new();

    // System & Context & Terminal
    reg.register(Arc::new(system::SystemStatsTool));
    reg.register(Arc::new(system::ListWindowsTool));
    reg.register(Arc::new(system::FocusWindowTool));
    reg.register(Arc::new(window_wait::WaitForWindowTool));
    reg.register(Arc::new(system::TypeTextTool));
    reg.register(Arc::new(system::ActiveContextTool));
    reg.register(Arc::new(terminal::ExecuteTerminalTool));
    reg.register(Arc::new(windows::SnapWindowTool));
    reg.register(Arc::new(windows::ControlHardwareSettingTool));
    reg.register(Arc::new(windows::LaunchAppTool));
    reg.register(Arc::new(windows::SendHotkeyTool));
    reg.register(Arc::new(windows::ScrollMouseTool));
    reg.register(Arc::new(orchestrator::MultiAppOrchestratorTool::new()));

    // ConPTY Interactive Terminal Sessions
    reg.register(Arc::new(terminal_session::TerminalSessionCreateTool));
    reg.register(Arc::new(terminal_session::TerminalSessionSendTool));
    reg.register(Arc::new(terminal_session::TerminalSessionReadTool));
    reg.register(Arc::new(terminal_session::TerminalSessionCloseTool));

    // Screen & CUA Computer Use & Set-of-Mark (SOM)
    reg.register(Arc::new(computer_use::ComputerUseTool::new()));
    reg.register(Arc::new(computer::ComputerTool::new()));
    reg.register(Arc::new(screen::TakeScreenshotTool));
    reg.register(Arc::new(screen::TakeRegionScreenshotTool));
    reg.register(Arc::new(screen_wait::WaitForScreenChangeTool));
    reg.register(Arc::new(som::ShowSomNumbersTool));
    reg.register(Arc::new(som::ClickSomNumberTool));

    // Windows UI Automation (UIA)
    reg.register(Arc::new(uia::FindUiElementTool));
    reg.register(Arc::new(uia::UiAutomationActuatorTool));
    reg.register(Arc::new(uia::DumpWindowAccessibilityTreeTool));

    // Dual-Path VLM Perception & Visual Grounding
    reg.register(Arc::new(vlm::VlmVisualGroundTool));
    reg.register(Arc::new(vlm::VlmDescribeScreenTool));

    // Browser Automation & DOM Tree Bridge
    reg.register(Arc::new(browser::BrowserDomInspectTool));
    reg.register(Arc::new(browser::BrowserActuateTool));
    reg.register(Arc::new(browser::BrowserTabsTool));

    // Files & Code
    reg.register(Arc::new(files::ReadFileTool));
    reg.register(Arc::new(files::WriteFileTool));
    reg.register(Arc::new(files::ListDirectoryTool));
    reg.register(Arc::new(files::SearchFilesTool));
    reg.register(Arc::new(code::CodeEditTool));
    reg.register(Arc::new(code::ApplyPatchTool));
    reg.register(Arc::new(git::GitStatusTool));
    reg.register(Arc::new(coding_agent::CodingAgentTool::new()));

    // Voice Text Manipulation
    reg.register(Arc::new(text_edit::VoiceTextEditTool));

    // Web
    reg.register(Arc::new(web::WebSearchTool));
    reg.register(Arc::new(web::FetchUrlTool));
    reg.register(Arc::new(web::DeepResearchTool));

    // Memory & Scheduler
    reg.register(Arc::new(memory::RememberTool));
    reg.register(Arc::new(memory::RecallTool));
    reg.register(Arc::new(memory::ListMemoriesTool));
    reg.register(Arc::new(crate::scheduler::SchedulerTool));
    reg.register(Arc::new(crate::mcp::McpCallTool));

    // Executable Skills & Self-Engineering
    reg.register(Arc::new(skills::ExecuteSkillTool));
    reg.register(Arc::new(skills::SelfEngineerSkillTool));

    // Hex Parity Tools (read-only, fenced <untrusted_data>)
    reg.register(Arc::new(hex_tools::OcrScreenshotTool));
    reg.register(Arc::new(hex_tools::SearchMeetingsTool));
    reg.register(Arc::new(hex_tools::GetMeetingNotesTool));

    reg
}




//! Tools module and default registry constructor

pub mod code;
pub mod files;
pub mod git;
pub mod memory;
pub mod registry;
pub mod screen;
pub mod som;
pub mod system;
pub mod terminal;
pub mod text_edit;
pub mod uia;
pub mod web;
pub mod windows;

use std::sync::Arc;
pub use registry::{Tool, ToolCategory, ToolDefinition, ToolError, ToolOutput, ToolRegistry};

pub fn create_default_tool_registry() -> ToolRegistry {
    let mut reg = ToolRegistry::new();

    // System & Context & Terminal
    reg.register(Arc::new(system::SystemStatsTool));
    reg.register(Arc::new(system::ListWindowsTool));
    reg.register(Arc::new(system::FocusWindowTool));
    reg.register(Arc::new(system::TypeTextTool));
    reg.register(Arc::new(system::ActiveContextTool));
    reg.register(Arc::new(terminal::ExecuteTerminalTool));
    reg.register(Arc::new(windows::SnapWindowTool));
    reg.register(Arc::new(windows::ControlHardwareSettingTool));

    // Screen & Set-of-Mark (SOM)
    reg.register(Arc::new(screen::TakeScreenshotTool));
    reg.register(Arc::new(som::ShowSomNumbersTool));
    reg.register(Arc::new(som::ClickSomNumberTool));

    // Windows UI Automation (UIA)
    reg.register(Arc::new(uia::FindUiElementTool));
    reg.register(Arc::new(uia::UiAutomationActuatorTool));
    reg.register(Arc::new(uia::DumpWindowAccessibilityTreeTool));

    // Files & Code
    reg.register(Arc::new(files::ReadFileTool));
    reg.register(Arc::new(files::WriteFileTool));
    reg.register(Arc::new(files::ListDirectoryTool));
    reg.register(Arc::new(files::SearchFilesTool));
    reg.register(Arc::new(code::CodeEditTool));
    reg.register(Arc::new(code::ApplyPatchTool));
    reg.register(Arc::new(git::GitStatusTool));

    // Voice Text Manipulation
    reg.register(Arc::new(text_edit::VoiceTextEditTool));

    // Web
    reg.register(Arc::new(web::WebSearchTool));
    reg.register(Arc::new(web::FetchUrlTool));

    // Memory
    reg.register(Arc::new(memory::RememberTool));
    reg.register(Arc::new(memory::RecallTool));
    reg.register(Arc::new(memory::ListMemoriesTool));

    reg
}



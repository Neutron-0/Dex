//! Tools module and default registry constructor

pub mod code;
pub mod files;
pub mod git;
pub mod memory;
pub mod registry;
pub mod screen;
pub mod system;
pub mod terminal;
pub mod web;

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

    // Screen
    reg.register(Arc::new(screen::TakeScreenshotTool));

    // Files & Code
    reg.register(Arc::new(files::ReadFileTool));
    reg.register(Arc::new(files::WriteFileTool));
    reg.register(Arc::new(files::ListDirectoryTool));
    reg.register(Arc::new(files::SearchFilesTool));
    reg.register(Arc::new(code::CodeEditTool));
    reg.register(Arc::new(code::ApplyPatchTool));
    reg.register(Arc::new(git::GitStatusTool));

    // Web
    reg.register(Arc::new(web::WebSearchTool));
    reg.register(Arc::new(web::FetchUrlTool));

    // Memory
    reg.register(Arc::new(memory::RememberTool));
    reg.register(Arc::new(memory::RecallTool));
    reg.register(Arc::new(memory::ListMemoriesTool));

    reg
}


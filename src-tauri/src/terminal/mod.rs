//! Terminal Subsystem Root: ConPTY Interactive Multiplexing & Process Lifecycles

pub mod conpty;
pub use conpty::{ConPtyManager, TerminalSession, TerminalSessionInfo};

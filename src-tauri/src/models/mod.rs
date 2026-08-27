//! Local Model Management Subsystem Root

pub mod catalog;
pub mod manager;
pub mod types;

pub use catalog::ModelCatalog;
pub use manager::ModelManager;
pub use types::{ModelCategory, ModelDownloadProgress, ModelSpec, ModelStatus};

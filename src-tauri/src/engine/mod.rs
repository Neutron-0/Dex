//! Core Execution Engine domain

pub mod agent_loop;
pub mod events;
pub mod executor;
pub mod laya;
pub mod llm;
pub mod planner;
pub mod runtime;
pub mod state;

pub use agent_loop::{AgentDecision, AgentTurnLoop, ToolLoopDetector};
pub use events::ExecutionEvent;
pub use laya::{LayaDecisionRequest, LayaDecisionResponse, LayaEngine, LayaPrediction, LayaQuestion};
pub use runtime::ExecutionRuntime;
pub use state::{
    DependencyType, Execution, ExecutionDependency, ExecutionPlan, ExecutionStatus, ExecutionStep,
    ExecutionSummary, StepStatus,
};

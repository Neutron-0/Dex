use dex_lib::engine::{ExecutionEvent, ExecutionRuntime, ExecutionStatus};

#[tokio::test]
async fn test_runtime_starts_and_completes_system_stats_execution() {
    let runtime = ExecutionRuntime::new_offline_in_memory();
    let mut rx = runtime.subscribe();

    let goal = "What is my current system memory usage?".to_string();
    let exec_id = runtime.start_execution(goal).await.expect("Failed to start execution");

    let mut saw_started = false;
    let mut saw_plan = false;
    let mut saw_step_started = false;
    let mut saw_tool_completed = false;
    let mut saw_completed = false;

    // Listen for events up to 5 seconds
    let timeout = tokio::time::sleep(tokio::time::Duration::from_secs(5));
    tokio::pin!(timeout);

    loop {
        tokio::select! {
            _ = &mut timeout => {
                break;
            }
            Ok(event) = rx.recv() => {
                match event {
                    ExecutionEvent::ExecutionStarted { execution_id, .. } if execution_id == exec_id => {
                        saw_started = true;
                    }
                    ExecutionEvent::PlanCreated { execution_id, .. } if execution_id == exec_id => {
                        saw_plan = true;
                    }
                    ExecutionEvent::StepStarted { execution_id, .. } if execution_id == exec_id => {
                        saw_step_started = true;
                    }
                    ExecutionEvent::ToolCompleted { execution_id, tool_name, .. } if execution_id == exec_id => {
                        assert_eq!(tool_name, "get_system_stats");
                        saw_tool_completed = true;
                    }
                    ExecutionEvent::ExecutionCompleted { execution_id, .. } if execution_id == exec_id => {
                        saw_completed = true;
                        break;
                    }
                    _ => {}
                }
            }
        }
    }

    assert!(saw_started, "ExecutionStarted event was not emitted");
    assert!(saw_plan, "PlanCreated event was not emitted");
    assert!(saw_step_started, "StepStarted event was not emitted");
    assert!(saw_tool_completed, "ToolCompleted event was not emitted");
    assert!(saw_completed, "ExecutionCompleted event was not emitted");

    let exec = runtime.get_execution(&exec_id).await.expect("Execution should exist in runtime");
    assert_eq!(exec.status, ExecutionStatus::Completed);
    assert!(exec.final_answer.is_some());
}

#[tokio::test]
async fn test_tool_registry_file_operations() {
    let runtime = ExecutionRuntime::new_offline_in_memory();
    let mut rx = runtime.subscribe();
    let goal = "List files in current directory".to_string();
    let exec_id = runtime.start_execution(goal).await.expect("Failed to start execution");
    let timeout = tokio::time::sleep(tokio::time::Duration::from_secs(5));
    tokio::pin!(timeout);

    let mut completed = false;
    loop {
        tokio::select! {
            _ = &mut timeout => {
                break;
            }
            Ok(event) = rx.recv() => {
                if let ExecutionEvent::ExecutionCompleted { execution_id, .. } = event {
                    if execution_id == exec_id {
                        completed = true;
                        break;
                    }
                }
            }
        }
    }

    assert!(completed, "Filesystem listing execution did not complete in time");
}

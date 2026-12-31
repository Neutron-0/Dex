// Graph Store — Visual Topology & Presentation State

import { create } from 'zustand';
import { Node, Edge, applyNodeChanges, applyEdgeChanges, NodeChange, EdgeChange } from '@xyflow/react';
import dagre from 'dagre';
import { ExecutionEvent, ExecutionPlan, ExecutionStep } from '../types/execution';

export interface GraphNodeData extends Record<string, unknown> {
  id: string;
  label: string;
  kind: 'input' | 'plan' | 'tool' | 'observation' | 'result' | 'error';
  stepNumber?: number;
  intent?: string;
  toolName?: string | null;
  thought?: string;
  status: 'pending' | 'executing' | 'success' | 'failed' | 'waiting_approval' | 'skipped' | 'cancelled';
  observationSummary?: string | null;
  payloadRef?: string | null;
  durationMs?: number | null;
  isActive?: boolean;
}

export type ExecutionNodeItem = Node<GraphNodeData, 'executionNode'>;

interface GraphStoreState {
  nodes: ExecutionNodeItem[];
  edges: Edge[];
  selectedNodeId: string | null;
  isInspectorOpen: boolean;
  /** Execution this graph belongs to. Step/result events from any other
   * run (e.g. delayed events after a History load, whose step ids can
   * collide) are dropped instead of mutating the displayed graph. */
  graphExecutionId: string | null;

  onNodesChange: (changes: NodeChange<ExecutionNodeItem>[]) => void;
  onEdgesChange: (changes: EdgeChange[]) => void;
  selectNode: (nodeId: string | null) => void;
  setInspectorOpen: (open: boolean) => void;
  setGraphFromPlan: (goal: string, plan: ExecutionPlan, executionId?: string | null) => void;
  setGraphFromSteps: (goal: string, steps: ExecutionStep[], executionId?: string | null) => void;
  processEvent: (event: ExecutionEvent) => void;
}

const nodeWidth = 260;
const nodeHeight = 90;

export function getLayoutedElements(nodes: ExecutionNodeItem[], edges: Edge[]) {
  const dagreGraph = new dagre.graphlib.Graph();
  dagreGraph.setDefaultEdgeLabel(() => ({}));
  dagreGraph.setGraph({ rankdir: 'TB', nodesep: 35, ranksep: 50 });

  nodes.forEach((node) => {
    dagreGraph.setNode(node.id, { width: nodeWidth, height: nodeHeight });
  });

  edges.forEach((edge) => {
    dagreGraph.setEdge(edge.source, edge.target);
  });

  dagre.layout(dagreGraph);

  const layoutedNodes: ExecutionNodeItem[] = nodes.map((node) => {
    const nodeWithPosition = dagreGraph.node(node.id);
    return {
      ...node,
      position: {
        x: nodeWithPosition.x - nodeWidth / 2,
        y: nodeWithPosition.y - nodeHeight / 2,
      },
    };
  });

  return { nodes: layoutedNodes, edges };
}

export const useGraphStore = create<GraphStoreState>((set, get) => ({
  nodes: [],
  edges: [],
  selectedNodeId: null,
  isInspectorOpen: false,
  graphExecutionId: null,

  onNodesChange: (changes) => {
    set({
      nodes: applyNodeChanges(changes, get().nodes),
    });
  },

  onEdgesChange: (changes) => {
    set({
      edges: applyEdgeChanges(changes, get().edges),
    });
  },

  selectNode: (nodeId) => {
    set({
      selectedNodeId: nodeId,
      isInspectorOpen: nodeId !== null,
    });
  },

  setInspectorOpen: (open) => set({ isInspectorOpen: open }),

  setGraphFromPlan: (goal: string, plan: ExecutionPlan, executionId?: string | null) => {
    const rawNodes: ExecutionNodeItem[] = [];
    const rawEdges: Edge[] = [];

    // 1. Input Node (Goal)
    const inputNodeId = 'input-node';
    rawNodes.push({
      id: inputNodeId,
      type: 'executionNode',
      position: { x: 0, y: 0 },
      data: {
        id: inputNodeId,
        label: goal,
        kind: 'input',
        intent: goal,
        status: 'success',
      },
    });

    let prevNodeId = inputNodeId;

    // 2. Step Nodes
    plan.steps.forEach((step, idx) => {
      const stepNodeId = `step-${step.id}`;
      const kind = step.tool_name ? 'tool' : 'plan';

      rawNodes.push({
        id: stepNodeId,
        type: 'executionNode',
        position: { x: 0, y: (idx + 1) * 110 },
        data: {
          id: stepNodeId,
          label: step.intent,
          kind,
          stepNumber: step.step_number,
          intent: step.intent,
          toolName: step.tool_name,
          thought: step.thought,
          status: step.status,
          observationSummary: step.observation_summary,
          payloadRef: step.payload_ref,
        },
      });

      rawEdges.push({
        id: `edge-${prevNodeId}-${stepNodeId}`,
        source: prevNodeId,
        target: stepNodeId,
        type: 'smoothstep',
        animated: step.status === 'executing',
        style: { stroke: 'var(--accent)', strokeWidth: 2 },
      });

      prevNodeId = stepNodeId;
    });

    const { nodes, edges } = getLayoutedElements(rawNodes, rawEdges);
    set({ nodes, edges, graphExecutionId: executionId ?? get().graphExecutionId });
  },

  // Rebuild the graph from a loaded execution's flat step list (History
  // replay — no PlanCreated event ever fires for these). Delegates to
  // setGraphFromPlan with a synthetic plan so node shape/layout match.
  setGraphFromSteps: (goal: string, steps: ExecutionStep[], executionId?: string | null) => {
    get().setGraphFromPlan(goal, {
      version: 1,
      goal,
      steps,
      created_at_ms: Date.now(),
    }, executionId ?? null);
    set({ selectedNodeId: null, isInspectorOpen: false });
  },

  processEvent: (event: ExecutionEvent) => {
    const { type, payload } = event;
    const { nodes, edges, graphExecutionId } = get();

    // Execution binding: once the graph belongs to a run, events from any
    // other run are dropped (step ids collide across runs). Before any
    // run is bound, only start/plan events may shape the graph.
    if (type !== 'ExecutionStarted') {
      if (graphExecutionId && payload.execution_id !== graphExecutionId) {
        return;
      }
      if (
        !graphExecutionId &&
        type !== 'PlanCreated' &&
        type !== 'PlanUpdated'
      ) {
        return;
      }
    }

    switch (type) {
      case 'ExecutionStarted':
        get().setGraphFromPlan(payload.goal, {
          version: 1,
          goal: payload.goal,
          steps: [],
          created_at_ms: payload.timestamp_ms,
        }, payload.execution_id);
        break;

      case 'PlanCreated':
      case 'PlanUpdated':
        get().setGraphFromPlan(payload.plan.goal, payload.plan, payload.execution_id);
        break;

      case 'StepStarted': {
        const stepNodeId = `step-${payload.step_id}`;
        set({
          nodes: nodes.map((n) => {
            if (n.id === stepNodeId) {
              return n.data.status === 'executing' && n.data.isActive === true
                ? n
                : { ...n, data: { ...n.data, status: 'executing', isActive: true } };
            }
            return n.data.isActive ? { ...n, data: { ...n.data, isActive: false } } : n;
          }),
          edges: edges.map((e) => {
            const shouldAnimate = e.target === stepNodeId;
            return e.animated === shouldAnimate ? e : { ...e, animated: shouldAnimate };
          }),
        });
        break;
      }

      case 'ToolCompleted': {
        // Merge-only: ToolCompleted carries payload_ref/duration; the
        // StepCompleted that follows carries neither and must not null
        // them out (previously live nodes lost both until history reload).
        const stepNodeId = `step-${payload.step_id}`;
        set({
          nodes: nodes.map((n) =>
            n.id === stepNodeId
              ? {
                  ...n,
                  data: {
                    ...n.data,
                    status: 'success',
                    isActive: false,
                    observationSummary: payload.observation_summary ?? n.data.observationSummary,
                    payloadRef: payload.payload_ref ?? n.data.payloadRef,
                    durationMs: payload.duration_ms ?? n.data.durationMs,
                  },
                }
              : n
          ),
          edges: edges.map((e) =>
            e.target === stepNodeId ? { ...e, animated: false } : e
          ),
        });
        break;
      }

      case 'StepCompleted': {
        const stepNodeId = `step-${payload.step_id}`;
        set({
          nodes: nodes.map((n) =>
            n.id === stepNodeId
              ? {
                  ...n,
                  data: {
                    ...n.data,
                    status: 'success',
                    isActive: false,
                    observationSummary: payload.observation_summary ?? n.data.observationSummary,
                  },
                }
              : n
          ),
          edges: edges.map((e) =>
            e.target === stepNodeId ? { ...e, animated: false } : e
          ),
        });
        break;
      }

      case 'ApprovalRequested': {
        // Parked step: waiting badge + stop edge animation (the plan
        // sentinel step id has no node and is ignored by the map).
        const stepNodeId = `step-${payload.step_id}`;
        set({
          nodes: nodes.map((n) =>
            n.id === stepNodeId
              ? { ...n, data: { ...n.data, status: 'waiting_approval' as const, isActive: false } }
              : n
          ),
          edges: edges.map((e) =>
            e.target === stepNodeId ? { ...e, animated: false } : e
          ),
        });
        break;
      }

      case 'ApprovalResolved': {
        const stepNodeId = `step-${payload.step_id}`;
        set({
          nodes: nodes.map((n) =>
            n.id === stepNodeId
              ? {
                  ...n,
                  data: {
                    ...n.data,
                    status: (payload.approved ? 'pending' : 'cancelled') as typeof n.data.status,
                    isActive: false,
                  },
                }
              : n
          ),
        });
        break;
      }

      case 'ExecutionPaused': {
        set({
          nodes: nodes.map((n) => ({ ...n, data: { ...n.data, isActive: false } })),
          edges: edges.map((e) => ({ ...e, animated: false })),
        });
        break;
      }

      case 'ExecutionResumed': {
        // Active step re-marks itself executing via StepStarted; here we
        // only clear the cancelled-by-pause visuals nothing set — edges
        // stay unanimated until then.
        break;
      }

      case 'StepFailed': {
        const stepNodeId = `step-${payload.step_id}`;
        set({
          nodes: nodes.map((n) =>
            n.id === stepNodeId
              ? {
                  ...n,
                  data: {
                    ...n.data,
                    status: 'failed',
                    isActive: false,
                    observationSummary: payload.error,
                  },
                }
              : n
          ),
          edges: edges.map((e) =>
            e.target === stepNodeId ? { ...e, animated: false } : e
          ),
        });
        break;
      }

      case 'ExecutionCompleted': {
        const resultNodeId = 'result-node';
        if (!nodes.some((n) => n.id === resultNodeId)) {
          const lastNode = nodes[nodes.length - 1];
          const newNodes: ExecutionNodeItem[] = [
            ...nodes,
            {
              id: resultNodeId,
              type: 'executionNode',
              position: { x: 0, y: 0 },
              data: {
                id: resultNodeId,
                label: 'Result Completed',
                kind: 'result' as const,
                intent: payload.final_answer,
                observationSummary: payload.final_answer,
                status: 'success' as const,
                durationMs: payload.total_duration_ms,
              },
            },
          ];
          const newEdges = [
            ...edges,
            {
              id: `edge-${lastNode?.id || 'input-node'}-${resultNodeId}`,
              source: lastNode?.id || 'input-node',
              target: resultNodeId,
              type: 'smoothstep',
              style: { stroke: 'var(--state-ok)', strokeWidth: 2 },
            },
          ];
          const { nodes: layoutedNodes, edges: layoutedEdges } = getLayoutedElements(newNodes, newEdges);
          set({ nodes: layoutedNodes, edges: layoutedEdges });
        }
        break;
      }

      case 'ExecutionCancelled': {
        // Stop the animation/active state instead of leaving the last
        // step spinning as if the run were still going.
        set({
          nodes: nodes.map((n) =>
            n.data.status === 'executing' || n.data.status === 'pending'
              ? { ...n, data: { ...n.data, status: 'cancelled' as const, isActive: false } }
              : { ...n, data: { ...n.data, isActive: false } }
          ),
          edges: edges.map((e) => ({ ...e, animated: false })),
        });
        break;
      }

      case 'ExecutionFailed': {
        set({
          nodes: nodes.map((n) =>
            n.data.isActive || n.data.status === 'executing'
              ? {
                  ...n,
                  data: {
                    ...n.data,
                    status: 'failed' as const,
                    isActive: false,
                    observationSummary: n.data.observationSummary || payload.error,
                  },
                }
              : { ...n, data: { ...n.data, isActive: false } }
          ),
          edges: edges.map((e) => ({ ...e, animated: false })),
        });
        break;
      }
    }
  },
}));

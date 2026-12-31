// Visual Execution Graph Canvas

import React, { useMemo } from 'react';
import {
  ReactFlow,
  Background,
  Controls,
  BackgroundVariant,
  NodeTypes,
} from '@xyflow/react';
import '@xyflow/react/dist/style.css';
import { useGraphStore } from '../../stores/graphStore';
import { ExecutionNode } from './nodes/ExecutionNode';
import { InspectorDrawer } from './InspectorDrawer';
import { Network } from 'lucide-react';

export const ExecutionGraph: React.FC = () => {
  const nodes = useGraphStore((s) => s.nodes);
  const edges = useGraphStore((s) => s.edges);
  const onNodesChange = useGraphStore((s) => s.onNodesChange);
  const onEdgesChange = useGraphStore((s) => s.onEdgesChange);
  const graphExecutionId = useGraphStore((s) => s.graphExecutionId);

  const nodeTypes: NodeTypes = useMemo(
    () => ({
      executionNode: ExecutionNode,
    }),
    []
  );

  return (
    <div className="relative w-full h-full bg-[var(--bg-elevated)] select-none overflow-hidden">
      {nodes.length === 0 ? (
        <div className="absolute inset-0 flex flex-col items-center justify-center text-center p-6 text-gray-500 pointer-events-none">
          <div className="p-4 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] mb-3 text-[var(--accent)] shadow-xl">
            <Network className="w-8 h-8" />
          </div>
          <h3 className="text-sm font-semibold text-gray-400">Execution Graph Awaiting Intent</h3>
          <p className="text-xs text-gray-600 max-w-sm mt-1">
            Submit a prompt in Chat to watch the execution topology dynamically form and progress.
          </p>
        </div>
      ) : null}

      <ReactFlow
        key={graphExecutionId ?? 'none'}
        nodes={nodes}
        edges={edges}
        onNodesChange={onNodesChange}
        onEdgesChange={onEdgesChange}
        nodeTypes={nodeTypes}
        fitView
        fitViewOptions={{ padding: 0.2 }}
        minZoom={0.2}
        maxZoom={1.8}
        proOptions={{ hideAttribution: true }}
      >
        <Background variant={BackgroundVariant.Dots} gap={20} size={1} color="var(--border-subtle)" />
        <Controls className="!bg-[var(--bg-elevated)] !border-[var(--border-subtle)] !fill-gray-300 !rounded-xl !shadow-2xl overflow-hidden" />
      </ReactFlow>

      <InspectorDrawer />
    </div>
  );
};

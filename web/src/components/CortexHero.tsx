import { lazy, Suspense } from 'react';
import type { MemoryKind, MemoryNode, MemorySummaryItem, VaultStatus } from '../types';
import { NeuralField } from './NeuralField';
import { VaultActivity } from './VaultActivity';

const Cortex3D = lazy(() => import('./Cortex3D').then(({ Cortex3D }) => ({ default: Cortex3D })));

interface CortexHeroProps {
  status: VaultStatus | null;
  allMemories: MemorySummaryItem[];
  nodes: MemoryNode[];
  target: string | null;
  onLocated: () => void;
  onOpenNote: (path: string) => void;
  paused: boolean;
  onBrowse: (filter: { type?: MemoryKind; assistant?: string }) => void;
}

export function CortexHero({ status, allMemories, nodes, target, onLocated, onOpenNote, paused, onBrowse }: CortexHeroProps) {
  return (
    <section className="cortex-stage" aria-label="Aion memory dashboard">
      <div className="cortex-map">
        <NeuralField paused={paused} />
        <Suspense fallback={<span className="network-loading" role="status" aria-label="Loading brain" />}>
          <Cortex3D key={status?.mode} paused={paused} nodes={nodes} target={target}
            onLocated={onLocated} onOpenNote={onOpenNote} />
        </Suspense>
      </div>
      <VaultActivity status={status} notes={allMemories} onBrowse={onBrowse} />
    </section>
  );
}

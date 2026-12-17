import { lazy, Suspense } from 'react';
import type { MemoryKind, MemoryNode, MemorySummaryItem, VaultStatus } from '../types';
import { NeuralField } from './NeuralField';
import { OrbitHud } from './OrbitHud';
import { VaultActivity } from './VaultActivity';

const Cortex3D = lazy(() => import('./Cortex3D').then(({ Cortex3D }) => ({ default: Cortex3D })));

interface CortexHeroProps {
  status: VaultStatus | null;
  allMemories: MemorySummaryItem[];
  nodes: MemoryNode[];
  onOpenNote: (path: string) => void;
  paused: boolean;
  onBrowse: (filter: { type?: MemoryKind; assistant?: string }) => void;
}

export function CortexHero({ status, allMemories, nodes, onOpenNote, paused, onBrowse }: CortexHeroProps) {
  return (
    <section className="cortex-stage" aria-label="Aion memory dashboard">
      <div className="cortex-map">
        <NeuralField />
        <div className="cortex-art">
          <OrbitHud />
          <Suspense fallback={<span className="network-loading" role="status" aria-label="Loading brain" />}>
            <Cortex3D paused={paused} nodes={nodes} onOpenNote={onOpenNote} />
          </Suspense>
        </div>
      </div>
      <VaultActivity status={status} notes={allMemories} onBrowse={onBrowse} />
    </section>
  );
}

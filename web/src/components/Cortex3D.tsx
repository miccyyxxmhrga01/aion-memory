import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { Group, Minus, Plus, Scan } from 'lucide-react';
import { post } from './exploration';
import type { MemoryNode } from '../types';
import type { BrainPalette } from './cortexGlow';
import { createCortexScene } from './cortexScene';
import { bindMemoryLinks, MemoryLinks } from './MemoryLinks';
import { useMapZoom } from './useMapZoom';

interface CortexProps {
  paused: boolean;
  nodes: MemoryNode[];
  palette: BrainPalette;
  highlights?: string[];
  target: string | null;
  onLocated: () => void;
  onOpenNote: (path: string) => void;
}

export function Cortex3D({ paused, nodes, palette, highlights, target, onLocated, onOpenNote }: CortexProps) {
  const host = useRef<HTMLCanvasElement>(null);
  const { viewport, art, view, zoom, zoomBy, center, pan, reset: resetZoom } = useMapZoom();
  const panning = useRef<{ id: number; x: number; y: number } | null>(null);
  const layer = useRef<HTMLDivElement>(null);
  const scene = useRef<ReturnType<typeof createCortexScene>>();
  const links = useRef<ReturnType<typeof bindMemoryLinks>>();
  const moved = useRef(false);
  const preview = useRef<HTMLButtonElement | null>(null);
  const [grouped, setGrouped] = useState(false);
  const [clusterStatus, setClusterStatus] = useState('');
  const [clusters, setClusters] = useState(new Map<string, { id: number; name: string }>());
  const groupKey = useMemo(
    () => (grouped ? JSON.stringify(nodes.filter((node) => !node.path.startsWith('source:'))) : ''),
    [nodes, grouped],
  );
  useEffect(() => {
    if (!grouped) {
      setClusters(new Map());
      setClusterStatus('');
      return;
    }
    const controller = new AbortController();
    setClusterStatus('Grouping…');
    post<{ mode: string; groups: { label: string; paths: string[] }[] }>(
      'explore/clusters',
      {},
      controller.signal,
    )
      .then(({ groups, mode }) => {
        if (controller.signal.aborted) return;
        const next = new Map<string, { id: number; name: string }>();
        groups.forEach((group, i) =>
          group.paths.forEach((path) =>
            next.set(path, {
              id: i + 1,
              name: group.label + ' · ' + group.paths.length + ' notes',
            }),
          ),
        );
        setClusters(next);
        setClusterStatus(
          groups.length
            ? groups.length +
                (groups.length === 1 ? ' group' : ' groups') +
                (mode === 'keyword' ? ' · keywords' : '')
            : 'No related notes',
        );
      })
      .catch(() => {
        if (!controller.signal.aborted) {
          setClusters(new Map());
          setClusterStatus('Grouping unavailable');
        }
      });
    return () => controller.abort();
  }, [grouped, groupKey]);
  const ranks = useMemo(() => new Map(highlights?.map((path, index) => [path, index + 1])), [highlights]);
  const selection = useMemo(
    () => JSON.stringify(nodes.filter((node) => ranks.has(node.path)).map((node) => node.path)),
    [nodes, ranks],
  );
  const previousSelection = useRef('[]');
  // Keep total marker area roughly constant beyond the first dozen notes.
  const density = Math.sqrt(12 / Math.max(12, nodes.length));
  const detail = Math.min(1, Math.max(0.31, density) * Math.sqrt(zoom));

  // Only one label may be active, even when keyboard focus and the pointer
  // are on different memories. A pointer drag must dismiss the label too.
  function showTitle(button: HTMLButtonElement | null) {
    if (preview.current === button) return;
    preview.current?.removeAttribute('data-preview');
    preview.current = button;
    button?.setAttribute('data-preview', '');
    const group = button?.dataset.cluster;
    layer.current
      ?.querySelectorAll<HTMLButtonElement>('button[data-cluster],button[data-peer]')
      .forEach((node) => node.toggleAttribute('data-peer', !!group && node.dataset.cluster === group));
    links.current?.highlight(button);
    scene.current?.illuminate();
  }

  useLayoutEffect(() => {
    if (!host.current || !art.current || !layer.current) return;
    links.current = bindMemoryLinks(layer.current);
    const model = createCortexScene({
      canvas: host.current,
      surface: art.current,
      layer: layer.current,
      palette,
      paused,
      zoom: () => view.current.scale,
      preview: () => preview.current,
      onStart: () => {
        moved.current = false;
      },
      onDrag: () => {
        moved.current = true;
        showTitle(null);
      },
      onProject: (points) => links.current?.draw(points),
      pan,
    });
    scene.current = model;
    return () => {
      model.dispose();
      scene.current = undefined;
      links.current = undefined;
    };
  }, []);

  useLayoutEffect(() => {
    if (!layer.current) return;
    if (!preview.current?.isConnected) preview.current = null;
    links.current = bindMemoryLinks(layer.current);
    links.current.highlight(preview.current);
    scene.current?.sync();
  }, [nodes, selection, clusters]);

  useLayoutEffect(() => scene.current?.configure(palette, paused), [palette, paused]);

  // Frame the whole result set once per question. Preserve the user's pan
  // and zoom on later re-renders, and leave keyboard focus in the question.
  useLayoutEffect(() => {
    if (!layer.current || selection === previousSelection.current) return;
    previousSelection.current = selection;
    links.current?.highlight(preview.current);
    scene.current?.illuminate();
    if (target) return;
    showTitle(null);
    resetZoom();
    const matches = layer.current.querySelectorAll<HTMLButtonElement>('[data-match].memory-node');
    if (!matches.length || matches.length > 12 || !viewport.current || !art.current) return;
    const frame = viewport.current.getBoundingClientRect();
    const size = art.current.clientWidth;
    const bounds = Array.from(matches, (button) => button.getBoundingClientRect());
    const left = Math.min(...bounds.map((r) => r.left)),
      right = Math.max(...bounds.map((r) => r.right));
    const top = Math.min(...bounds.map((r) => r.top)),
      bottom = Math.max(...bounds.map((r) => r.bottom));
    const scale = Math.min(1.9, (frame.width - 56) / (right - left), (frame.height - 116) / (bottom - top));
    if (!size || scale < 1.25) return;
    zoomBy(scale);
    pan(
      ((frame.left + frame.right - left - right) * scale) / 2,
      ((frame.top + frame.bottom - top - bottom) * scale) / 2 - 14,
    );
  }, [selection, target]);

  useLayoutEffect(() => {
    if (!target) return;
    const index = nodes.findIndex((node) => node.path === target);
    const button = layer.current?.querySelectorAll('button')[index];
    if (button) {
      center(button, Math.max(2.5, view.current.scale));
      button.focus({ preventScroll: true });
      showTitle(button);
    }
    onLocated();
  }, [target, nodes, onLocated]);

  useLayoutEffect(() => {
    links.current?.placeTitle();
  }, [zoom]);

  function resetMap() {
    showTitle(null);
    resetZoom();
    scene.current?.reset();
  }

  return (
    <>
      <div
        ref={viewport}
        className="map-viewport"
        data-zoomed={zoom > 1}
        onDoubleClick={(event) => {
          if (!(event.target as Element).closest('button')) resetMap();
        }}
        onKeyDownCapture={(event) => {
          if (event.ctrlKey || event.metaKey || event.altKey) return;
          switch (event.key) {
            case '+':
            case '=':
              zoomBy(1.25);
              break;
            case '-':
              zoomBy(0.8);
              break;
            case 'Home':
            case '0':
              resetMap();
              break;
            default:
              return;
          }
          event.preventDefault();
        }}
        onPointerDownCapture={(event) => {
          if (!event.isPrimary || event.button !== 0) return;
          moved.current = false;
          if (view.current.scale === 1 || (event.target as Element).closest('.memory-node')) return;
          event.stopPropagation();
          (event.target as Element).setPointerCapture(event.pointerId);
          panning.current = { id: event.pointerId, x: event.clientX, y: event.clientY };
        }}
        onPointerMoveCapture={(event) => {
          const drag = panning.current;
          if (!drag || drag.id !== event.pointerId) return;
          event.stopPropagation();
          const dx = event.clientX - drag.x,
            dy = event.clientY - drag.y;
          if (!moved.current && Math.hypot(dx, dy) < 5) return;
          moved.current = true;
          showTitle(null);
          pan(dx, dy);
          drag.x = event.clientX;
          drag.y = event.clientY;
        }}
        onLostPointerCapture={() => {
          panning.current = null;
        }}
      >
        <div className="cortex-art">
          <div ref={art} className="cortex-interaction">
            <canvas
              className="cortex-canvas"
              tabIndex={0}
              ref={host}
              role="img"
              aria-label="3D memory network. Drag a dot to pull the threads or drag the background to rotate. Use plus or minus to zoom and Home to reset."
            />
            <div
              ref={layer}
              className="memory-layer"
              role="group"
              aria-label="Notes and originals"
              data-filtered={selection !== '[]' || undefined}
              data-crowded={ranks.size > 12 || undefined}
              data-paused={paused}
              style={{ '--detail': detail } as CSSProperties}
            >
              <MemoryLinks nodes={nodes} />
              {nodes.map(({ path, title }) => {
                const cluster = clusters.get(path);
                const source = path.startsWith('source:');
                const rank = ranks.get(path);
                return (
                  <button
                    key={path}
                    type="button"
                    className="memory-node"
                    data-thread={source || undefined}
                    data-match={rank}
                    data-cluster={cluster?.id}
                    aria-description={cluster?.name}
                    aria-label={`${rank ? `Match ${rank}, ` : ''}${source ? 'Original, ' : ''}${title}`}
                    aria-haspopup={source ? undefined : 'dialog'}
                    onPointerEnter={(e) => {
                      if (!e.buttons && e.pointerType !== 'touch') showTitle(e.currentTarget);
                    }}
                    onPointerLeave={(e) => {
                      if (preview.current === e.currentTarget) showTitle(null);
                    }}
                    onFocus={(e) => {
                      if (!e.currentTarget.matches(':focus-visible')) return;
                      if (view.current.scale > 1) center(e.currentTarget);
                      showTitle(e.currentTarget);
                    }}
                    onBlur={(e) => {
                      if (preview.current === e.currentTarget) showTitle(null);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Escape') showTitle(null);
                    }}
                    onClick={(event) => {
                      showTitle(null);
                      if (!moved.current || !event.detail) onOpenNote(path);
                    }}
                  >
                    <span className="memory-title" aria-hidden="true">
                      {rank && <strong>#{rank} </strong>}
                      {source && 'Original · '}
                      {title}
                      {cluster && <small className="topic-name">{cluster.name}</small>}
                    </span>
                    {rank && ranks.size <= 12 && (
                      <b className="match-rank" aria-hidden="true">
                        {rank}
                      </b>
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </div>
      <div className="map-controls" role="group" aria-label="Map controls">
        {grouped && (
          <span className="cluster-status" role="status">
            {clusterStatus}
          </span>
        )}
        <button
          type="button"
          title="Group related notes"
          aria-label="Group related notes"
          aria-pressed={grouped}
          onClick={() => {
            showTitle(null);
            setGrouped(!grouped);
          }}
        >
          <Group size={16} />
        </button>
        <button
          type="button"
          aria-label="Zoom out"
          title="Zoom out (−)"
          disabled={zoom <= 1}
          onClick={() => zoomBy(0.8)}
        >
          <Minus size={16} />
        </button>
        <button type="button" aria-label="Reset map" title="Reset map (Home)" onClick={resetMap}>
          <Scan size={15} />
        </button>
        <button
          type="button"
          aria-label="Zoom in"
          title="Zoom in (+)"
          disabled={zoom >= 4}
          onClick={() => zoomBy(1.25)}
        >
          <Plus size={16} />
        </button>
      </div>
    </>
  );
}

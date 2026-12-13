import { useEffect, useId, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getNodeLabel, CELL_COLORS } from "../../utils/map";
import { loadMapLayout, spriteTransform, MAP_WIDTH, MAP_HEIGHT } from "../../utils/mapLayout";
import type { MapLayout, SheetRect } from "../../utils/mapLayout";
import type { BattleNode } from "../../types";

interface MapRouteViewProps {
  mapDisplay: string;
  nodes: BattleNode[];
  onCellClick?: (cellNo: number) => void;
  mapMaxWidth?: number;
}

// A live sortie caches the map a few seconds after it starts.
const LOAD_ATTEMPTS = 30;
const LOAD_INTERVAL_MS = 1000;
const FALLBACK_PADDING = 60;

/** One rectangle of the sprite sheet, drawn at the origin in its own size. */
function SheetCrop({ sheetId, frame }: { sheetId: string; frame: SheetRect }) {
  return (
    <svg width={frame.w} height={frame.h} viewBox={`${frame.x} ${frame.y} ${frame.w} ${frame.h}`}>
      <use href={`#${sheetId}`} />
    </svg>
  );
}

/** Display the map with the sortie route overlaid */
export function MapRouteView({ mapDisplay, nodes, onCellClick, mapMaxWidth }: MapRouteViewProps) {
  // useId may contain characters that are awkward in a URL fragment.
  const sheetId = `map-sheet-${useId().replace(/[^a-zA-Z0-9_-]/g, "")}`;
  const [layout, setLayout] = useState<MapLayout | null>(null);
  const [loading, setLoading] = useState(true);

  // The layout depends on the map only: a new node must not reload the sheet.
  useEffect(() => {
    let cancelled = false;
    setLayout(null);
    setLoading(true);
    loadMapLayout(() => invoke<MapLayout>("get_map_layout", { mapDisplay }), {
      attempts: LOAD_ATTEMPTS,
      wait: () => new Promise((resolve) => setTimeout(resolve, LOAD_INTERVAL_MS)),
      isCancelled: () => cancelled,
      onPending: (pending) => {
        setLayout(pending);
        setLoading(false);
      },
    }).then((result) => {
      if (cancelled) return;
      setLayout(result);
      setLoading(false);
    });
    return () => {
      cancelled = true;
    };
  }, [mapDisplay]);

  if (loading) return null;
  if (!layout || (!layout.ready && layout.spots.length === 0)) {
    return (
      <div className="map-route-no-data">
        マップデータ未取得（該当マップに出撃するとキャッシュされます）
      </div>
    );
  }

  const spotByNo = new Map(layout.spots.map((spot) => [spot.no, spot]));
  const visitedSpots = new Set(nodes.map((node) => node.cell_no));
  const visitedCells = nodes.flatMap((node) => {
    const spot = spotByNo.get(node.cell_no);
    return spot ? [{ node, spot }] : [];
  });

  if (visitedCells.length === 0 && !layout.ready) {
    return <div className="map-route-no-data">ルート座標データなし</div>;
  }

  // Without the sheet, fit the view to the spots and join them with lines.
  let viewBox = `0 0 ${MAP_WIDTH} ${MAP_HEIGHT}`;
  let aspect = MAP_HEIGHT / MAP_WIDTH;
  if (!layout.ready) {
    const xs = layout.spots.map((spot) => spot.x);
    const ys = layout.spots.map((spot) => spot.y);
    const left = Math.min(...xs) - FALLBACK_PADDING;
    const top = Math.min(...ys) - FALLBACK_PADDING;
    const width = Math.max(...xs) - Math.min(...xs) + FALLBACK_PADDING * 2;
    const height = Math.max(...ys) - Math.min(...ys) + FALLBACK_PADDING * 2;
    viewBox = `${left} ${top} ${width} ${height}`;
    aspect = height / width;
  }

  const startSpot = layout.spots.find((spot) => !spot.line_start);

  return (
    <div className="map-route-container">
      <div
        className="map-route-wrapper"
        style={{ position: "relative", width: "100%", maxWidth: mapMaxWidth != null ? `${mapMaxWidth}px` : "600px", margin: "0 auto" }}
      >
        <div style={{ width: "100%", paddingBottom: `${aspect * 100}%` }} />
        <svg
          style={{ position: "absolute", left: 0, top: 0, width: "100%", height: "100%" }}
          viewBox={viewBox}
          preserveAspectRatio="xMidYMid meet"
        >
          {layout.ready && (
            <>
              <defs>
                <image id={sheetId} href={layout.sheet} width={layout.sheet_w} height={layout.sheet_h} />
              </defs>
              <g style={{ pointerEvents: "none" }}>
                {layout.layers.map((frame, i) => (
                  <g key={`layer-${i}`} transform={`scale(${MAP_WIDTH / frame.w} ${MAP_HEIGHT / frame.h})`}>
                    <SheetCrop sheetId={sheetId} frame={frame} />
                  </g>
                ))}
                {layout.sprites.map((sprite, i) => {
                  const dimmed = sprite.is_line && !visitedSpots.has(sprite.spot_no);
                  return (
                    <g
                      key={`sprite-${sprite.spot_no}-${i}`}
                      transform={spriteTransform(sprite)}
                      style={dimmed ? { filter: "grayscale(100%)", opacity: 0.4 } : undefined}
                    >
                      <SheetCrop sheetId={sheetId} frame={sprite.frame} />
                    </g>
                  );
                })}
              </g>
            </>
          )}
          {!layout.ready &&
            layout.spots.map((spot) =>
              spot.line_start ? (
                <line
                  key={`conn-${spot.no}`}
                  x1={spot.line_start[0]}
                  y1={spot.line_start[1]}
                  x2={spot.x}
                  y2={spot.y}
                  stroke="rgba(64,192,216,0.4)"
                  strokeWidth="2"
                  strokeDasharray="6 4"
                />
              ) : null,
            )}
          {startSpot && (
            <g>
              <circle cx={startSpot.x} cy={startSpot.y} r={14} fill="none" stroke="rgba(76,175,80,0.8)" strokeWidth="3" strokeDasharray="4 3" />
              <text x={startSpot.x} y={startSpot.y + 1} textAnchor="middle" dominantBaseline="central"
                fill="#4caf50" fontSize="11" fontWeight="bold" style={{ pointerEvents: "none" }}>
                出撃
              </text>
            </g>
          )}
          {visitedCells.map(({ node, spot }, i) => {
            const isBoss = node.event_id === 5 || node.event_kind === 5;
            const isNonBattle = node.battle == null;
            const color = isNonBattle && (node.event_kind === 4 || node.event_kind === 5) ? "#b0bec5" : (CELL_COLORS[node.event_kind] ?? "#78909c");
            const label = getNodeLabel(mapDisplay, node.cell_no) ?? String(node.cell_no);
            return (
              <g key={`cell-${i}`} style={{ cursor: (onCellClick && !isNonBattle) ? "pointer" : "default" }}
                onClick={() => { if (!isNonBattle) onCellClick?.(node.cell_no); }}>
                <circle cx={spot.x} cy={spot.y} r={isBoss ? 18 : 14} fill={color} stroke="#fff" strokeWidth="1.5" />
                <text x={spot.x} y={spot.y} textAnchor="middle" dominantBaseline="central"
                  fill="#fff" fontSize={label.length > 2 ? "9" : isBoss ? "14" : "11"} fontWeight="bold"
                  style={{ pointerEvents: "none" }}>
                  {label}
                </text>
              </g>
            );
          })}
        </svg>
      </div>
    </div>
  );
}

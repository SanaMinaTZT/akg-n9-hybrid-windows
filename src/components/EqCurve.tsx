import React, { useCallback, useEffect, useRef, useState } from 'react';
import { EQ_FREQS } from '../types';

interface EqCurveProps {
  gains: number[];
  mini?: boolean;
  onChange?: (nextGains: number[]) => void;
  onCommit?: (nextGains: number[]) => void;
  onDragStateChange?: (dragging: boolean) => void;
}

function buildSmoothPath(pts: { x: number; y: number }[]): string {
  if (pts.length === 0) return '';
  let d = `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[Math.max(0, i - 1)];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[Math.min(pts.length - 1, i + 2)];
    const cp1x = p1.x + (p2.x - p0.x) / 6;
    const cp1y = p1.y + (p2.y - p0.y) / 6;
    const cp2x = p2.x - (p3.x - p1.x) / 6;
    const cp2y = p2.y - (p3.y - p1.y) / 6;
    d += ` C ${cp1x.toFixed(1)} ${cp1y.toFixed(1)}, ${cp2x.toFixed(1)} ${cp2y.toFixed(1)}, ${p2.x.toFixed(1)} ${p2.y.toFixed(1)}`;
  }
  return d;
}

export const EqCurve: React.FC<EqCurveProps> = ({
  gains,
  mini = false,
  onChange,
  onCommit,
  onDragStateChange,
}) => {
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [dragIdx, setDragIdx] = useState<number | null>(null);
  const latestGainsRef = useRef<number[]>(gains);
  if (dragIdx === null) {
    latestGainsRef.current = gains;
  }

  const width = mini ? 310 : 620;
  const height = mini ? 64 : 158;
  const padL = mini ? 8 : 38;
  const padR = mini ? 8 : 16;
  const padT = mini ? 10 : 14;
  const padB = mini ? 10 : 26;
  const plotW = width - padL - padR;
  const plotH = height - padT - padB;

  const safeGains = gains.length === 10 ? gains : [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

  const points = safeGains.map((g, idx) => {
    const x = padL + (idx / (safeGains.length - 1)) * plotW;
    const clamped = Math.max(-6, Math.min(6, g));
    const norm = (6 - clamped) / 12; // +6 at top, -6 at bottom
    const y = padT + norm * plotH;
    return { x, y, g: clamped };
  });

  const linePath = buildSmoothPath(points);
  const areaPath = `${linePath} L ${points[points.length - 1].x.toFixed(1)} ${(padT + plotH).toFixed(1)} L ${points[0].x.toFixed(1)} ${(padT + plotH).toFixed(1)} Z`;
  const zeroY = padT + plotH / 2;

  const clientYToGain = (clientY: number): number => {
    const el = svgRef.current;
    if (!el) return 0;
    const rect = el.getBoundingClientRect();
    if (rect.height <= 0) return 0;
    const svgY = ((clientY - rect.top) / rect.height) * height;
    const norm = Math.max(0, Math.min(1, (svgY - padT) / plotH));
    const raw = 6 - norm * 12;
    return Math.round(raw * 2) / 2; // 0.5 dB steps
  };

  const handlePointerDown = (idx: number, e: React.PointerEvent<SVGCircleElement>) => {
    if (mini || !onChange) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragIdx(idx);
    onDragStateChange?.(true);
    const next = [...latestGainsRef.current];
    next[idx] = clientYToGain(e.clientY);
    latestGainsRef.current = next;
    onChange(next);
  };

  const handlePointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    if (dragIdx === null || !onChange) return;
    const next = [...latestGainsRef.current];
    const g = clientYToGain(e.clientY);
    if (next[dragIdx] !== g) {
      next[dragIdx] = g;
      latestGainsRef.current = next;
      onChange(next);
    }
  };

  const handlePointerUp = useCallback(() => {
    if (dragIdx === null) return;
    setDragIdx(null);
    onDragStateChange?.(false);
    onCommit?.(latestGainsRef.current);
  }, [dragIdx, onCommit, onDragStateChange]);

  useEffect(() => {
    if (dragIdx === null) return;
    const onBlur = () => handlePointerUp();
    window.addEventListener('blur', onBlur);
    return () => window.removeEventListener('blur', onBlur);
  }, [dragIdx, handlePointerUp]);

  return (
    <svg
      ref={svgRef}
      viewBox={`0 0 ${width} ${height}`}
      className={mini ? 'eq-svg eq-svg-mini' : 'eq-svg eq-interactive'}
      preserveAspectRatio="none"
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerUp}
      onLostPointerCapture={handlePointerUp}
    >
      <defs>
        <linearGradient id={mini ? 'eqAreaMini' : 'eqAreaMain'} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#F5A623" stopOpacity="0.34" />
          <stop offset="75%" stopColor="#F5A623" stopOpacity="0.06" />
          <stop offset="100%" stopColor="#F5A623" stopOpacity="0.0" />
        </linearGradient>
        <filter id="amberGlow" x="-20%" y="-20%" width="140%" height="140%">
          <feGaussianBlur stdDeviation="2.5" result="blur" />
          <feMerge>
            <feMergeNode in="blur" />
            <feMergeNode in="SourceGraphic" />
          </feMerge>
        </filter>
      </defs>

      {/* Horizontal grid */}
      {[0, 0.25, 0.5, 0.75, 1].map((t) => {
        const y = padT + t * plotH;
        return (
          <line
            key={t}
            x1={padL}
            y1={y}
            x2={width - padR}
            y2={y}
            stroke={t === 0.5 ? 'rgba(255,255,255,0.14)' : 'rgba(255,255,255,0.05)'}
            strokeDasharray={t === 0.5 ? '3 3' : undefined}
            strokeWidth="1"
          />
        );
      })}

      {/* Vertical band lines */}
      {points.map((pt, i) => (
        <line
          key={i}
          x1={pt.x}
          y1={padT}
          x2={pt.x}
          y2={padT + plotH}
          stroke={dragIdx === i ? 'rgba(245,166,35,0.32)' : 'rgba(255,255,255,0.04)'}
          strokeWidth="1"
        />
      ))}

      {/* Y-axis labels */}
      {!mini && (
        <g fill="#7A8190" fontSize="10" fontFamily="Segoe UI, system-ui">
          <text x="4" y={padT + 4}>+6dB</text>
          <text x="10" y={zeroY + 3}>0dB</text>
          <text x="6" y={padT + plotH + 3}>-6dB</text>
        </g>
      )}

      {/* Area fill & glowing curve */}
      <path d={areaPath} fill={`url(#${mini ? 'eqAreaMini' : 'eqAreaMain'})`} />
      <path
        d={linePath}
        fill="none"
        stroke="#F5A623"
        strokeWidth={mini ? '2' : '2.4'}
        strokeLinecap="round"
        filter="url(#amberGlow)"
      />

      {/* Interactive band nodes & X labels */}
      {!mini &&
        points.map((pt, i) => {
          const isDragging = dragIdx === i;
          return (
            <g key={i}>
              <circle
                cx={pt.x}
                cy={pt.y}
                r={isDragging ? '11' : '8'}
                fill={isDragging ? 'rgba(245,166,35,0.28)' : 'rgba(245,166,35,0.14)'}
              />
              <circle
                cx={pt.x}
                cy={pt.y}
                r={isDragging ? '5' : '3.8'}
                fill="#F5A623"
                stroke="#14171C"
                strokeWidth="1.5"
              />
              {/* Invisible generous hit target for effortless dragging */}
              <circle
                cx={pt.x}
                cy={pt.y}
                r="14"
                fill="transparent"
                style={{ cursor: onChange ? 'ns-resize' : 'default' }}
                onPointerDown={(e) => handlePointerDown(i, e)}
              />
              {isDragging && (
                <text
                  x={pt.x}
                  y={Math.max(11, pt.y - 11)}
                  textAnchor="middle"
                  fill="#F5A623"
                  fontSize="10"
                  fontWeight="700"
                  fontFamily="Segoe UI, system-ui"
                >
                  {pt.g > 0 ? `+${pt.g.toFixed(1)}` : pt.g.toFixed(1)}dB
                </text>
              )}
              <text
                x={pt.x}
                y={height - 6}
                textAnchor="middle"
                fill={isDragging ? '#F5A623' : '#7A8190'}
                fontSize="10"
                fontFamily="Segoe UI, system-ui"
              >
                {EQ_FREQS[i]}
              </text>
            </g>
          );
        })}
    </svg>
  );
};

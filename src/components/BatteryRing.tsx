import React from 'react';

interface BatteryRingProps {
  percent: number | null;
  connected: boolean;
  label?: string;
}

export const BatteryRing: React.FC<BatteryRingProps> = ({
  percent,
  connected,
  label = 'BATTERY',
}) => {
  const val = percent ?? 0;
  const r = 46;
  const cx = 60;
  const cy = 60;
  // 250-degree open arc at bottom
  const arcTotal = 250;
  const circumference = 2 * Math.PI * r;
  const arcLen = (arcTotal / 360) * circumference;
  const filledLen = connected ? (val / 100) * arcLen : 0;

  return (
    <div className="battery-ring-wrap">
      <svg viewBox="0 0 120 112" className="battery-ring-svg">
        <defs>
          <linearGradient id="batGrad" x1="0" y1="1" x2="1" y2="0">
            <stop offset="0%" stopColor="#D97706" />
            <stop offset="55%" stopColor="#F5A623" />
            <stop offset="100%" stopColor="#FCD34D" />
          </linearGradient>
        </defs>
        <circle
          cx={cx}
          cy={cy}
          r={r}
          fill="none"
          stroke="rgba(255,255,255,0.08)"
          strokeWidth="8"
          strokeLinecap="round"
          strokeDasharray={`${arcLen} ${circumference}`}
          transform={`rotate(145 ${cx} ${cy})`}
        />
        <circle
          cx={cx}
          cy={cy}
          r={r}
          fill="none"
          stroke="url(#batGrad)"
          strokeWidth="8"
          strokeLinecap="round"
          strokeDasharray={`${filledLen} ${circumference}`}
          transform={`rotate(145 ${cx} ${cy})`}
          style={{ transition: 'stroke-dasharray 0.55s cubic-bezier(0.22,1,0.36,1)' }}
        />
      </svg>
      <div className="battery-ring-center">
        <div className="battery-val">{connected && percent !== null ? `${percent}%` : '--'}</div>
        <div className="battery-label">{label}</div>
      </div>
    </div>
  );
};

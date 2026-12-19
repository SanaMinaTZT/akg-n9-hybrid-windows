import React from 'react';
import { invoke } from '@tauri-apps/api/core';
import { BatteryWarning, Radio } from 'lucide-react';
import akgBlack from '../assets/akg_n9_black.png';
import akgWhite from '../assets/akg_n9_white.png';
import { DICT, Lang } from '../i18n';
import { DeviceState } from '../types';

interface ConnectToastProps {
  state: DeviceState;
  animKey: number;
  lang: Lang;
  kind?: 'connect' | 'low-battery';
  batteryThreshold?: number | null;
}

export const ConnectToast: React.FC<ConnectToastProps> = ({
  state,
  animKey,
  lang,
  kind = 'connect',
  batteryThreshold = null,
}) => {
  const t = DICT[lang];
  const headphoneImg = state.color === 'white' ? akgWhite : akgBlack;
  const isLowBat = kind === 'low-battery';
  const isCritical = isLowBat && (batteryThreshold ?? state.battery ?? 20) <= 10;
  const modeLabel =
    state.ancMode === 'anc'
      ? t.modeShortAnc
      : state.ancMode === 'ambient'
        ? t.modeShortAmbient
        : state.ancMode === 'talkthru'
          ? t.modeShortTalkthru
          : t.modeShortOff;

  return (
    <div
      key={animKey}
      className={`toast-shell ${isLowBat ? (isCritical ? 'critical-bat' : 'low-bat') : ''}`}
      onClick={() => invoke('open_main_console')}
      title={t.toastClickTip}
    >
      <div className="toast-shimmer" />
      <div className={`toast-badge ${isLowBat ? (isCritical ? 'critical-bat' : 'low-bat') : ''}`}>
        {isLowBat ? (
          <BatteryWarning size={12} />
        ) : (
          <Radio size={11} className="amber-text" />
        )}
        <span>
          {isLowBat
            ? isCritical
              ? t.toastLowBat10
              : t.toastLowBat20
            : state.connectionMode === 'bluetooth'
              ? t.toastBadgeBt
              : t.toastBadge}
        </span>
      </div>

      <div className="toast-visual">
        <div className="toast-ripple r1" />
        <div className="toast-ripple r2" />
        <img src={headphoneImg} alt="AKG N9 Hybrid" className="toast-headphone" />
      </div>

      <div className="toast-footer">
        <div>
          <div className="toast-title">AKG N9 Hybrid</div>
          <div className="toast-sub">
            {isLowBat
              ? isCritical
                ? t.toastLowBatSub10
                : t.toastLowBatSub20
              : `${state.color === 'white' ? t.colorWhite : t.colorBlack} · ${modeLabel} · ${state.latencyMs}ms`}
          </div>
        </div>
        <div className={`toast-bat ${isLowBat ? 'low-bat' : ''}`}>
          <span className="toast-bat-num">
            {state.battery !== null ? `${state.battery}%` : '--'}
          </span>
        </div>
      </div>
    </div>
  );
};

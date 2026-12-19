import React, { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AlertCircle, ArrowRight, Lock, Radio, Settings } from 'lucide-react';
import akgBlack from '../assets/akg_n9_black.png';
import akgWhite from '../assets/akg_n9_white.png';
import { DICT, Lang } from '../i18n';
import { AKG_N9_PRESETS, DEFAULT_CAPABILITIES, DeviceState } from '../types';
import { EqCurve } from './EqCurve';

interface TrayFlyoutProps {
  state: DeviceState;
  setState: React.Dispatch<React.SetStateAction<DeviceState>>;
  lang: Lang;
  onDragStateChange: (dragging: boolean) => void;
}

export const TrayFlyout: React.FC<TrayFlyoutProps> = ({
  state,
  setState,
  lang,
  onDragStateChange,
}) => {
  const t = DICT[lang];
  const caps = state.capabilities ?? DEFAULT_CAPABILITIES;
  const headphoneImg = state.color === 'white' ? akgWhite : akgBlack;
  const [errMsg, setErrMsg] = useState<string | null>(null);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (timerRef.current) window.clearTimeout(timerRef.current);
    };
  }, []);

  const isRangeCommitKey = (key: string) =>
    key === 'ArrowLeft' ||
    key === 'ArrowRight' ||
    key === 'ArrowUp' ||
    key === 'ArrowDown' ||
    key === 'Home' ||
    key === 'End' ||
    key === 'PageUp' ||
    key === 'PageDown';

  const activeGains =
    state.eqGains && state.eqGains.length === 10
      ? state.eqGains
      : (AKG_N9_PRESETS.find((p) => p.id === state.eqPresetId)?.gains ?? AKG_N9_PRESETS[0].gains);

  const runCmd = async (cmd: string, args?: Record<string, unknown>) => {
    try {
      const next = await invoke<DeviceState>(cmd, args);
      if (next) setState(next);
      setErrMsg(null);
    } catch (err) {
      const msg = typeof err === 'string' ? err : String(err);
      console.error(cmd, msg);
      setErrMsg(msg);
      if (timerRef.current) window.clearTimeout(timerRef.current);
      timerRef.current = window.setTimeout(() => setErrMsg(null), 3500);
    }
  };

  const commitLevel = (lvl: number) => {
    runCmd('set_anc_level', { level: lvl });
  };

  return (
    <div className="flyout-shell">
      <div className="flyout-header">
        <div className="flyout-head-left">
          <img src={headphoneImg} alt="AKG N9" className="flyout-thumb" />
          <div>
            <div className="flyout-title">AKG N9 Hybrid</div>
            <div className="flyout-meta">
              <Radio size={11} className="amber-text" />
              <span>
                {state.headsetConnected
                  ? `${state.connectionMode === 'bluetooth' ? 'BT' : '2.4GHz'} • ${
                      state.battery !== null ? `${state.battery}%` : '--'
                    }`
                  : t.flyoutWaiting}
              </span>
              <span className={`mini-dot ${state.headsetConnected ? 'on' : ''}`} />
            </div>
          </div>
        </div>
        <button
          className="icon-btn"
          title={t.openConsoleTip}
          onClick={() => invoke('open_main_console')}
        >
          <Settings size={15} />
        </button>
      </div>

      {errMsg && (
        <div className="flyout-err">
          <AlertCircle size={12} />
          <span>{errMsg}</span>
        </div>
      )}

      {/* Noise Control */}
      <div className="flyout-card">
        <div className="flyout-anc-grid">
          {(
            [
              { id: 'anc', label: t.modeShortAnc },
              { id: 'ambient', label: t.modeShortAmbient },
              { id: 'talkthru', label: t.modeShortTalkthru },
              { id: 'off', label: t.modeShortOff },
            ] as const
          ).map((m) => (
            <button
              key={m.id}
              className={`flyout-anc-btn ${state.ancMode === m.id ? 'active' : ''}`}
              onClick={() => runCmd('set_anc_mode', { mode: m.id })}
            >
              {m.label}
            </button>
          ))}
        </div>
        <div className="flyout-slider-row">
          <span>{t.ancStrengthFlyout}</span>
          <input
            type="range"
            min={1}
            max={7}
            value={state.ancLevel}
            disabled={state.ancMode === 'off' || state.ancMode === 'talkthru'}
            onPointerDown={() => onDragStateChange(true)}
            onChange={(e) => setState((s) => ({ ...s, ancLevel: Number(e.target.value) }))}
            onPointerUp={(e) => {
              onDragStateChange(false);
              commitLevel(Number((e.target as HTMLInputElement).value));
            }}
            onPointerCancel={() => onDragStateChange(false)}
            onBlur={() => onDragStateChange(false)}
            onKeyUp={(e) => {
              if (isRangeCommitKey(e.key)) {
                commitLevel(Number((e.target as HTMLInputElement).value));
              }
            }}
            className="studio-range"
          />
          <span className="mono-val">{state.ancLevel}</span>
        </div>
      </div>

      {/* EQ Preview */}
      <div className="flyout-card">
        <div className="flyout-eq-pills">
          {[7, 3, 2, 1].map((id) => {
            const p = AKG_N9_PRESETS.find((x) => x.id === id)!;
            return (
              <button
                key={id}
                className={`preset-pill ${state.eqPresetId === id ? 'active' : ''}`}
                onClick={() => runCmd('set_eq_preset', { categoryId: id })}
              >
                {t.presetNames[id] ?? p.shortName}
              </button>
            );
          })}
        </div>
        <EqCurve gains={activeGains} mini />
      </div>

      {/* 2x2 Quick Toggles */}
      <div className="flyout-toggle-grid">
        <label className={`flyout-toggle-item ${!caps.hiRes ? 'cap-disabled' : ''}`}>
          <span>{t.hiResShort}</span>
          <input
            type="checkbox"
            disabled={!caps.hiRes}
            checked={state.hiResAudio}
            onChange={(e) => runCmd('set_hires_audio', { enabled: e.target.checked })}
          />
          <span className="switch-ui" />
        </label>

        <label className="flyout-toggle-item" title={state.hiResAudio ? t.spatial3dLockedTip : undefined}>
          <span>{t.spatial3d}</span>
          <input
            type="checkbox"
            disabled={state.hiResAudio}
            checked={state.spatial3dOn}
            onChange={(e) =>
              runCmd('set_spatial_3d', {
                enabled: e.target.checked,
                mode: state.spatial3dMode,
              })
            }
          />
          <span className="switch-ui" />
        </label>

        <label className="flyout-toggle-item">
          <span>VoiceAware</span>
          <input
            type="checkbox"
            checked={state.voiceAwareOn}
            onChange={(e) =>
              runCmd('set_voice_aware', {
                enabled: e.target.checked,
                level: state.voiceAwareLevel || 2,
              })
            }
          />
          <span className="switch-ui" />
        </label>

        <label className="flyout-toggle-item">
          <span className="flex-center">
            <Lock size={11} className="amber-text" /> {t.focusLockBtn}
          </span>
          <input
            type="checkbox"
            checked={state.focusLock24g}
            onChange={(e) => runCmd('set_focus_lock_24g', { enabled: e.target.checked })}
          />
          <span className="switch-ui" />
        </label>
      </div>

      <footer className="flyout-footer">
        <span className="flyout-foot-txt">{t.flyoutSourceLabel(state.activeSource)}</span>
        <button
          className="open-console-btn"
          onClick={() => invoke('open_main_console')}
        >
          <span>{t.openConsole}</span>
          <ArrowRight size={13} />
        </button>
      </footer>
    </div>
  );
};

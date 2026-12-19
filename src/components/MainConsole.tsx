import React, { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  AlertCircle,
  Bluetooth,
  CheckCircle2,
  ClipboardCopy,
  Cpu,
  FolderOpen,
  Hand,
  Languages,
  Lock,
  Mic,
  Minus,
  Moon,
  PhoneCall,
  Power,
  Radio,
  RefreshCw,
  RotateCcw,
  Settings2,
  Shield,
  Sliders,
  Sparkles,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import akgBlack from '../assets/akg_n9_black.png';
import akgWhite from '../assets/akg_n9_white.png';
import { ColorPref, DICT, Lang, loadSavedColor, saveColor } from '../i18n';
import { AKG_N9_PRESETS, DEFAULT_CAPABILITIES, DeviceState, FirmwareCapabilities } from '../types';
import { BatteryRing } from './BatteryRing';
import { EqCurve } from './EqCurve';

interface MainConsoleProps {
  state: DeviceState;
  setState: React.Dispatch<React.SetStateAction<DeviceState>>;
  lang: Lang;
  onToggleLang: () => void;
  refreshing: boolean;
  onRefresh: () => Promise<boolean>;
  onDragStateChange: (dragging: boolean) => void;
}

interface CmdFeedback {
  ok: boolean;
  text: string;
}

type StudioTab = 'audio' | 'call' | 'device';

export const MainConsole: React.FC<MainConsoleProps> = ({
  state,
  setState,
  lang,
  onToggleLang,
  refreshing,
  onRefresh,
  onDragStateChange,
}) => {
  const win = useMemo(() => getCurrentWindow(), []);
  const t = DICT[lang];
  const caps: FirmwareCapabilities = state.capabilities ?? DEFAULT_CAPABILITIES;
  const headphoneImg = state.color === 'white' ? akgWhite : akgBlack;
  const [activeTab, setActiveTab] = useState<StudioTab>('audio');
  const [colorPref, setColorPref] = useState<ColorPref>(() => loadSavedColor());
  const [feedback, setFeedback] = useState<CmdFeedback | null>(null);
  const [confirmPowerOff, setConfirmPowerOff] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [autostartEnabled, setAutostartEnabled] = useState(false);
  const timerRef = useRef<number | null>(null);
  const confirmTimerRef = useRef<number | null>(null);
  const slowTimerRef = useRef<number | null>(null);
  const slowBusyRef = useRef(false);

  useEffect(() => {
    invoke<boolean>('get_autostart_enabled')
      .then((on) => setAutostartEnabled(Boolean(on)))
      .catch(() => {});
    return () => {
      if (timerRef.current) window.clearTimeout(timerRef.current);
      if (confirmTimerRef.current) window.clearTimeout(confirmTimerRef.current);
      if (slowTimerRef.current) window.clearTimeout(slowTimerRef.current);
    };
  }, []);

  const handleToggleAutostart = async (next: boolean) => {
    setAutostartEnabled(next);
    try {
      const saved = await invoke<boolean>('set_autostart_enabled', { enabled: next });
      setAutostartEnabled(saved);
      showFeedback(true, saved ? t.fbAutostartOn : t.fbAutostartOff);
    } catch (err) {
      setAutostartEnabled(!next);
      showFeedback(false, String(err), 3600);
    }
  };

  const handleOpenLogs = async () => {
    try {
      await invoke<string>('open_log_dir');
    } catch {
      showFeedback(false, t.fbLogOpenFail, 3200);
    }
  };

  const handleCopyDiagnostics = async () => {
    try {
      const summary = await invoke<string>('get_diagnostics_summary');
      await navigator.clipboard.writeText(summary);
      showFeedback(true, t.fbDiagCopied, 3000);
    } catch (err) {
      showFeedback(false, String(err), 3600);
    }
  };

  const isRangeCommitKey = (key: string) =>
    key === 'ArrowLeft' ||
    key === 'ArrowRight' ||
    key === 'ArrowUp' ||
    key === 'ArrowDown' ||
    key === 'Home' ||
    key === 'End' ||
    key === 'PageUp' ||
    key === 'PageDown';

  const showFeedback = (ok: boolean, text: string, duration = 2600) => {
    setFeedback({ ok, text });
    if (timerRef.current) window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => setFeedback(null), duration);
  };

  const armConfirm = (kind: 'power' | 'reset') => {
    if (confirmTimerRef.current) window.clearTimeout(confirmTimerRef.current);
    if (kind === 'power') {
      setConfirmPowerOff(true);
      setConfirmReset(false);
    } else {
      setConfirmReset(true);
      setConfirmPowerOff(false);
    }
    confirmTimerRef.current = window.setTimeout(() => {
      setConfirmPowerOff(false);
      setConfirmReset(false);
    }, 4500);
  };

  const runCmd = async (
    cmd: string,
    args?: Record<string, unknown>,
    okLabel?: string,
  ) => {
    const isLinkRestartCmd = cmd === 'set_hires_audio' || cmd === 'set_smart_audio_video';
    if (isLinkRestartCmd && slowBusyRef.current) return;
    if (isLinkRestartCmd) slowBusyRef.current = true;
    let succeeded = false;
    try {
      const next = await invoke<DeviceState>(cmd, args);
      if (next) setState(next);
      succeeded = true;
      if (okLabel) showFeedback(true, okLabel);
    } catch (err) {
      const msg = typeof err === 'string' ? err : String(err);
      console.error(cmd, msg);
      showFeedback(false, msg, 4200);
    } finally {
      if (isLinkRestartCmd) {
        if (!succeeded) {
          slowBusyRef.current = false;
        } else {
          if (slowTimerRef.current) window.clearTimeout(slowTimerRef.current);
          slowTimerRef.current = window.setTimeout(() => {
            slowBusyRef.current = false;
          }, 2200);
        }
      }
    }
  };

  const handleRefresh = async () => {
    const ok = await onRefresh();
    if (ok) {
      showFeedback(true, t.fbRefreshed, 1800);
    }
  };

  const currentGains =
    state.eqGains && state.eqGains.length === 10
      ? state.eqGains
      : (AKG_N9_PRESETS.find((p) => p.id === state.eqPresetId)?.gains ?? [0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

  const lrLabel =
    state.lrBalanceLevel === 100
      ? t.lrCenter
      : state.lrBalanceLevel < 100
        ? `L${100 - state.lrBalanceLevel}`
        : `R${state.lrBalanceLevel - 100}`;

  const commitAncLevel = (lvl: number) => {
    runCmd('set_anc_level', { level: lvl }, t.fbLevel(lvl));
  };

  const commitLrBalance = (v: number) => {
    const clamped = Math.max(84, Math.min(116, v));
    const lbl = clamped === 100 ? t.lrCenter : clamped < 100 ? `L${100 - clamped}` : `R${clamped - 100}`;
    runCmd(
      'set_lr_balance',
      { enabled: clamped !== 100, level: clamped },
      clamped === 100 ? t.fbLrCenter : t.fbLrSet(lbl),
    );
  };

  const toggleColor = () => {
    const nextPref: ColorPref =
      colorPref === 'auto' ? 'black' : colorPref === 'black' ? 'white' : 'auto';
    setColorPref(nextPref);
    saveColor(nextPref);
    runCmd('set_color_override', { color: nextPref });
  };

  const capEntries: Array<{ key: keyof FirmwareCapabilities; label: string; supported: boolean }> = [
    { key: 'hiRes', label: t.capLabels.hiRes, supported: caps.hiRes },
    { key: 'adaptiveAnc', label: t.capLabels.adaptiveAnc, supported: caps.adaptiveAnc },
    { key: 'autoComp', label: t.capLabels.autoComp, supported: caps.autoComp },
    { key: 'autoPlayPause', label: t.capLabels.autoPlayPause, supported: caps.autoPlayPause },
    { key: 'maxVolLimiter', label: t.capLabels.maxVolLimiter, supported: caps.maxVolLimiter },
    { key: 'smartAudioVideo', label: t.capLabels.smartAudioVideo, supported: caps.smartAudioVideo },
    { key: 'silentNow', label: t.capLabels.silentNow, supported: caps.silentNow },
    { key: 'callSettings', label: t.capLabels.callSettings, supported: caps.callSettings },
    { key: 'voicePrompts', label: t.capLabels.voicePrompts, supported: caps.voicePrompts },
    { key: 'personiFi', label: t.capLabels.personiFi, supported: caps.personiFi },
    { key: 'gestures', label: t.capLabels.gestures, supported: caps.gestures },
  ];

  return (
    <div className="console-shell">
      {/* Custom Frameless Studio Titlebar */}
      <header className="titlebar" data-tauri-drag-region>
        <div className="titlebar-left" data-tauri-drag-region>
          <div className="brand-mark" data-tauri-drag-region>AKG</div>
          <span className="brand-title" data-tauri-drag-region>AKG N9 Hybrid</span>
          <span className="brand-sep" data-tauri-drag-region>•</span>
          <span className="brand-sub" data-tauri-drag-region>{t.studioConsole}</span>
        </div>

        <div className="titlebar-right">
          <div
            className={`status-pill ${
              state.headsetConnected
                ? state.connectionMode === 'bluetooth'
                  ? 'bt-online'
                  : 'online'
                : state.donglePresent
                  ? 'standby'
                  : 'offline'
            }`}
            title={state.headsetConnected ? t.rttTip : undefined}
          >
            <span className="dot" />
            {state.headsetConnected
              ? state.connectionMode === 'bluetooth'
                ? t.btOnline(state.latencyMs)
                : t.dongleOnline(state.latencyMs)
              : state.donglePresent
                ? t.dongleStandby
                : t.dongleOffline}
          </div>

          <button
            className="icon-chip lang-chip"
            title={t.langSwitchTip}
            onClick={onToggleLang}
          >
            <Languages size={12} className="amber-text" />
            <span>{lang === 'zh' ? '中 / EN' : 'EN / 中'}</span>
          </button>

          <button
            className="icon-chip"
            title={colorPref === 'auto' || state.colorAuto ? t.colorTipAuto : t.colorTipManual}
            onClick={toggleColor}
          >
            <span className={`color-swatch ${state.color}`} />
            <span>
              {colorPref === 'auto'
                ? `${t.colorAutoTag} · ${state.color === 'black' ? t.colorBlack : t.colorWhite}`
                : state.color === 'black'
                  ? t.colorBlack
                  : t.colorWhite}
            </span>
          </button>

          <button
            className="icon-btn"
            title={t.previewToastTip}
            onClick={() => invoke('preview_connect_toast')}
          >
            <Sparkles size={14} />
          </button>

          <button
            className={`icon-btn ${refreshing ? 'spin' : ''}`}
            title={t.refreshTip}
            onClick={handleRefresh}
          >
            <RefreshCw size={14} />
          </button>

          <button className="win-btn" title={t.minimizeTip} onClick={() => win.minimize()}>
            <Minus size={14} />
          </button>
          <button
            className="win-btn win-close"
            title={t.hideTrayTip}
            onClick={() => win.hide()}
          >
            <X size={14} />
          </button>
        </div>
      </header>

      {/* Main Bento Grid */}
      <main className="bento-body">
        {/* Left Hero Panel */}
        <aside className="hero-card glass-card">
          <div className="hero-stage">
            <div className="hero-glow" />
            <img
              src={headphoneImg}
              alt="AKG N9 Hybrid"
              className={`hero-img ${state.headsetConnected ? 'hero-float' : 'hero-dim'}`}
              draggable={false}
            />
          </div>

          <BatteryRing
            percent={state.battery}
            connected={state.headsetConnected}
            label={t.batteryLabel}
          />

          <div className="dongle-badge" title={`Link: ${state.sku}`}>
            {state.connectionMode === 'bluetooth' ? (
              <Bluetooth size={13} className="cyan-text" />
            ) : (
              <Radio size={13} className="amber-text" />
            )}
            <span>
              {state.headsetConnected
                ? t.dongleBadgeOn(state.firmwareHeadset, state.firmwareDongle, state.connectionMode)
                : t.dongleBadgeOff}
            </span>
          </div>

          {/* Connected Devices + 2.4G Focus Lock */}
          <div className="devices-section">
            <div className="section-mini-head">
              <span>{t.audioSources}</span>
              <button
                className={`lock-pill ${state.focusLock24g ? 'active' : ''}`}
                title={t.focusLockTip}
                onClick={() =>
                  runCmd(
                    'set_focus_lock_24g',
                    { enabled: !state.focusLock24g },
                    !state.focusLock24g ? t.fbFocusOn : t.fbFocusOff,
                  )
                }
              >
                <Lock size={11} />
                <span>{t.focusLockBtn}</span>
              </button>
            </div>

            <div className="device-list">
              <button
                className={`device-row ${state.activeSource === 'dongle' ? 'active' : ''}`}
                onClick={() => runCmd('set_audio_source', { source: 'dongle' }, t.fbSrcDongle)}
              >
                <span className="src-dot" />
                <span className="device-name">{t.pcDongle}</span>
                {state.activeSource === 'dongle' && (
                  <span className="active-tag">{t.activeTag}</span>
                )}
              </button>

              {(state.auxAvailable || state.activeSource === 'aux') && (
                <button
                  className={`device-row ${state.activeSource === 'aux' ? 'active' : ''}`}
                  onClick={() => runCmd('set_audio_source', { source: 'aux' }, t.fbSrcAux)}
                >
                  <span className="src-dot" />
                  <span className="device-name">{t.auxLineIn}</span>
                  {state.activeSource === 'aux' && (
                    <span className="active-tag">{t.activeTag}</span>
                  )}
                </button>
              )}

              {state.pairedDevices.length > 0 ? (() => {
                const hasExplicitActive = state.pairedDevices.some((p) => p.active);
                return state.pairedDevices.slice(0, 3).map((peer) => {
                  const isActiveBt =
                    state.activeSource === 'bluetooth' &&
                    (hasExplicitActive ? peer.active : peer.connected);
                  return (
                    <button
                      key={peer.mac}
                      className={`device-row ${isActiveBt ? 'active' : ''}`}
                      onClick={() =>
                        peer.connected && (!hasExplicitActive || peer.active)
                          ? runCmd('set_audio_source', { source: 'bluetooth' }, t.fbSrcBt(peer.name))
                          : runCmd('connect_bt_device', { mac: peer.mac }, t.fbConnectBt(peer.name))
                      }
                    >
                      <Bluetooth size={12} className={peer.connected ? 'amber-text' : 'muted-icon'} />
                      <span className="device-name" title={`${peer.name} (${peer.mac})`}>
                        {peer.name}
                      </span>
                      {isActiveBt ? (
                        <span className="active-tag">{t.activeTag}</span>
                      ) : peer.connected ? (
                        <span className="linked-tag">{t.linkedTag}</span>
                      ) : null}
                    </button>
                  );
                });
              })() : (
                <div className="device-row muted-row">
                  <Bluetooth size={12} className="muted-icon" />
                  <span className="device-name">{t.btStandby}</span>
                </div>
              )}
            </div>
          </div>
        </aside>

        {/* Right Control Column */}
        <section className="controls-col">
          {/* 3-Tab Studio Switcher */}
          <nav className="studio-tabs" role="tablist">
            <button
              role="tab"
              aria-selected={activeTab === 'audio'}
              className={`studio-tab ${activeTab === 'audio' ? 'active' : ''}`}
              onClick={() => setActiveTab('audio')}
            >
              <Sliders size={13} />
              <span>{t.tabAudio}</span>
            </button>
            <button
              role="tab"
              aria-selected={activeTab === 'call'}
              className={`studio-tab ${activeTab === 'call' ? 'active' : ''}`}
              onClick={() => setActiveTab('call')}
            >
              <PhoneCall size={13} />
              <span>{t.tabCallSmart}</span>
            </button>
            <button
              role="tab"
              aria-selected={activeTab === 'device'}
              className={`studio-tab ${activeTab === 'device' ? 'active' : ''}`}
              onClick={() => setActiveTab('device')}
            >
              <Settings2 size={13} />
              <span>{t.tabDevice}</span>
            </button>
          </nav>

          {/* ==================== TAB 1: AUDIO & ANC ==================== */}
          {activeTab === 'audio' && (
            <>
              {/* Card 1: Ambient Sound Control */}
              <div className="glass-card panel-card">
                <div className="card-head">
                  <div className="card-title">
                    <Shield size={15} className="amber-text" />
                    <span>{t.ambientTitle}</span>
                  </div>
                  <span className="card-hint">
                    {state.ancMode === 'anc'
                      ? t.modeAnc
                      : state.ancMode === 'ambient'
                        ? t.modeAmbient
                        : state.ancMode === 'talkthru'
                          ? t.modeTalkthru
                          : t.modeOff}
                  </span>
                </div>

                <div className="segmented-4">
                  {(
                    [
                      { id: 'anc', label: t.modeShortAnc, full: t.modeAnc },
                      { id: 'ambient', label: t.modeShortAmbient, full: t.modeAmbient },
                      { id: 'talkthru', label: t.modeShortTalkthru, full: t.modeTalkthru },
                      { id: 'off', label: t.modeShortOff, full: t.modeOff },
                    ] as const
                  ).map((m) => (
                    <button
                      key={m.id}
                      className={`seg-btn ${state.ancMode === m.id ? 'active' : ''}`}
                      onClick={() =>
                        runCmd('set_anc_mode', { mode: m.id }, t.fbMode(m.full))
                      }
                    >
                      {m.label}
                    </button>
                  ))}
                </div>

                <div className="anc-sliders-grid">
                  <div className="slider-box">
                    <div className="slider-head">
                      <span>{t.ancStrength}</span>
                      <span className="mono-val">{state.ancLevel} / 7</span>
                    </div>
                    <input
                      type="range"
                      min={1}
                      max={7}
                      step={1}
                      value={state.ancLevel}
                      disabled={state.ancMode === 'off' || state.ancMode === 'talkthru'}
                      onPointerDown={() => onDragStateChange(true)}
                      onChange={(e) => {
                        const lvl = Number(e.target.value);
                        setState((s) => ({ ...s, ancLevel: lvl }));
                      }}
                      onPointerUp={(e) => {
                        onDragStateChange(false);
                        commitAncLevel(Number((e.target as HTMLInputElement).value));
                      }}
                      onPointerCancel={() => onDragStateChange(false)}
                      onBlur={() => onDragStateChange(false)}
                      onKeyUp={(e) => {
                        if (isRangeCommitKey(e.key)) {
                          commitAncLevel(Number((e.target as HTMLInputElement).value));
                        }
                      }}
                      className="studio-range"
                    />
                  </div>

                  <div className="slider-box">
                    <div className="slider-head">
                      <span>{t.voiceAware}</span>
                      <span className="mono-val">
                        {!state.voiceAwareOn
                          ? t.vaOff
                          : state.voiceAwareLevel === 1
                            ? t.vaLow
                            : state.voiceAwareLevel === 2
                              ? t.vaMed
                              : t.vaHigh}
                      </span>
                    </div>
                    <div className="va-pills">
                      {[
                        { key: 'off', label: t.vaOff, on: false, lvl: 1 },
                        { key: 'low', label: t.vaLow, on: true, lvl: 1 },
                        { key: 'med', label: t.vaMed, on: true, lvl: 2 },
                        { key: 'high', label: t.vaHigh, on: true, lvl: 3 },
                      ].map((opt) => {
                        const active =
                          (!state.voiceAwareOn && !opt.on) ||
                          (state.voiceAwareOn && opt.on && state.voiceAwareLevel === opt.lvl);
                        return (
                          <button
                            key={opt.key}
                            className={`mini-pill ${active ? 'active' : ''}`}
                            onClick={() =>
                              runCmd(
                                'set_voice_aware',
                                { enabled: opt.on, level: opt.lvl },
                                t.fbVa(opt.label),
                              )
                            }
                          >
                            {opt.label}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                </div>

                <div className="toggle-row-2">
                  <label
                    className={`inline-toggle ${!caps.adaptiveAnc ? 'cap-disabled' : ''}`}
                    title={caps.adaptiveAnc ? t.adaptiveAncTip : t.capUnsupported}
                  >
                    <span>{t.adaptiveAnc}</span>
                    <input
                      type="checkbox"
                      disabled={!caps.adaptiveAnc}
                      checked={state.adaptiveAnc}
                      onChange={(e) =>
                        runCmd(
                          'set_adaptive_anc',
                          { enabled: e.target.checked },
                          e.target.checked ? t.fbAdaptOn : t.fbAdaptOff,
                        )
                      }
                    />
                    <span className="switch-ui" />
                  </label>

                  <label
                    className={`inline-toggle ${!caps.autoComp ? 'cap-disabled' : ''}`}
                    title={caps.autoComp ? t.autoCompTip : t.capUnsupported}
                  >
                    <span>{t.autoComp}</span>
                    <input
                      type="checkbox"
                      disabled={!caps.autoComp}
                      checked={state.autoCompensation}
                      onChange={(e) =>
                        runCmd(
                          'set_auto_compensation',
                          { enabled: e.target.checked },
                          e.target.checked ? t.fbCompOn : t.fbCompOff,
                        )
                      }
                    />
                    <span className="switch-ui" />
                  </label>
                </div>
              </div>

              {/* Card 2: 10-Band Parametric Studio EQ */}
              <div className="glass-card panel-card eq-card">
                <div className="card-head">
                  <div className="card-title">
                    <Sliders size={15} className="amber-text" />
                    <span>{t.eqTitle}</span>
                    {state.eqPresetId === 101 && <span className="custom-tag">{t.eqCustomTag}</span>}
                  </div>
                  <div className="preset-pills">
                    {AKG_N9_PRESETS.map((p) => {
                      const pLabel = t.presetNames[p.id] ?? p.shortName;
                      return (
                        <button
                          key={p.id}
                          className={`preset-pill ${state.eqPresetId === p.id ? 'active' : ''}`}
                          onClick={() =>
                            runCmd(
                              'set_eq_preset',
                              { categoryId: p.id },
                              p.id < 0 ? t.fbEqOff : t.fbEqPreset(pLabel),
                            )
                          }
                        >
                          {pLabel}
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="eq-chart-box" title={t.eqDragTip}>
                  <EqCurve
                    gains={currentGains}
                    onDragStateChange={onDragStateChange}
                    onChange={(nextGains) =>
                      setState((s) => ({ ...s, eqPresetId: 101, eqGains: nextGains }))
                    }
                    onCommit={(nextGains) =>
                      runCmd('set_custom_eq', { gains: nextGains }, t.fbEqCustom)
                    }
                  />
                </div>

                <div className="enhance-pills">
                  <button
                    className={`enhance-pill cyan ${state.hiResAudio ? 'active' : ''}`}
                    disabled={!caps.hiRes}
                    title={caps.hiRes ? undefined : t.capUnsupported}
                    onClick={() =>
                      runCmd(
                        'set_hires_audio',
                        { enabled: !state.hiResAudio },
                        !state.hiResAudio ? t.fbHiResOn : t.fbHiResOff,
                      )
                    }
                  >
                    <span className="enh-dot" />
                    <span>{state.hiResAudio ? t.hiResOn : t.hiResOff}</span>
                  </button>

                  <button
                    className={`enhance-pill ${state.spatial3dOn ? 'active' : ''}`}
                    disabled={state.hiResAudio}
                    title={state.hiResAudio ? t.spatial3dLockedTip : t.spatial3dTip}
                    onClick={() => {
                      const modeId =
                        state.spatial3dMode >= 1 && state.spatial3dMode <= 3
                          ? state.spatial3dMode
                          : 1;
                      const modeLbl =
                        t.spatialModes.find((m) => m.id === modeId)?.label ?? t.spatialModes[0].label;
                      runCmd(
                        'set_spatial_3d',
                        {
                          enabled: !state.spatial3dOn,
                          mode: modeId,
                        },
                        !state.spatial3dOn ? t.fbSpatialOn(modeLbl) : t.fbSpatialOff,
                      );
                    }}
                  >
                    <span>{t.spatial3d}</span>
                  </button>

                  {state.spatial3dOn && !state.hiResAudio && (
                    <div className="spatial-modes">
                      {t.spatialModes.map((m) => (
                        <button
                          key={m.id}
                          className={`dur-chip ${state.spatial3dMode === m.id ? 'active' : ''}`}
                          onClick={() =>
                            runCmd(
                              'set_spatial_3d',
                              { enabled: true, mode: m.id },
                              t.fbSpatialOn(m.label),
                            )
                          }
                        >
                          {m.label}
                        </button>
                      ))}
                    </div>
                  )}

                  <button
                    className={`enhance-pill ${state.lowVolEq ? 'active' : ''}`}
                    disabled={state.hiResAudio}
                    title={state.hiResAudio ? t.lowVolEqLockedTip : t.lowVolEqTip}
                    onClick={() =>
                      runCmd(
                        'set_low_vol_eq',
                        { enabled: !state.lowVolEq },
                        !state.lowVolEq ? t.fbLowVolOn : t.fbLowVolOff,
                      )
                    }
                  >
                    <span>{t.lowVolEq}</span>
                  </button>

                  <button
                    className={`enhance-pill ${state.personiFiOn ? 'active' : ''}`}
                    disabled={state.hiResAudio || !caps.personiFi}
                    title={
                      !caps.personiFi
                        ? t.capUnsupported
                        : state.hiResAudio
                          ? t.personiFiLockedTip
                          : t.personiFiTip
                    }
                    onClick={() =>
                      runCmd(
                        'set_personi_fi',
                        { enabled: !state.personiFiOn },
                        !state.personiFiOn ? t.fbPersoniFiOn : t.fbPersoniFiOff,
                      )
                    }
                  >
                    <span>{t.personiFi}</span>
                  </button>
                </div>
              </div>

              {/* Bottom Strip: Quick Settings */}
              <div className="bottom-strip">
                <div className="glass-card quick-card">
                  <div className="quick-top">
                    <span>{t.smartTalk}</span>
                    <label className="switch-wrap">
                      <input
                        type="checkbox"
                        checked={state.smartTalkOn}
                        onChange={(e) =>
                          runCmd(
                            'set_smart_talk',
                            {
                              enabled: e.target.checked,
                              sec: state.smartTalkSec || 5,
                            },
                            e.target.checked
                              ? t.fbSmartTalkOn(state.smartTalkSec || 5)
                              : t.fbSmartTalkOff,
                          )
                        }
                      />
                      <span className="switch-ui" />
                    </label>
                  </div>
                  <div className="mini-dur-row">
                    <span className="quick-sub">{t.smartTalkSub(state.smartTalkSec || 5)}</span>
                    <div className="dur-group">
                      {[5, 15, 20].map((sec) => (
                        <button
                          key={sec}
                          className={`dur-chip ${(state.smartTalkSec || 5) === sec ? 'active' : ''}`}
                          onClick={() =>
                            runCmd(
                              'set_smart_talk',
                              { enabled: state.smartTalkOn, sec },
                              state.smartTalkOn ? t.fbSmartTalkOn(sec) : `${sec}s`,
                            )
                          }
                        >
                          {sec}s
                        </button>
                      ))}
                    </div>
                  </div>
                </div>

                <div
                  className="glass-card quick-card"
                  title={state.hiResAudio ? t.lrLockedTip : t.lrTip}
                >
                  <div className="quick-top">
                    <span className="flex-center">
                      <Volume2 size={13} className="amber-text" /> {t.lrBalance}
                    </span>
                    <span className="mono-val">{lrLabel}</span>
                  </div>
                  <input
                    type="range"
                    min={84}
                    max={116}
                    step={1}
                    value={Math.max(84, Math.min(116, state.lrBalanceLevel))}
                    disabled={state.hiResAudio}
                    onPointerDown={() => onDragStateChange(true)}
                    onChange={(e) => {
                      const v = Number(e.target.value);
                      setState((s) => ({ ...s, lrBalanceLevel: v }));
                    }}
                    onPointerUp={(e) => {
                      onDragStateChange(false);
                      commitLrBalance(Number((e.target as HTMLInputElement).value));
                    }}
                    onPointerCancel={() => onDragStateChange(false)}
                    onBlur={() => onDragStateChange(false)}
                    onKeyUp={(e) => {
                      if (isRangeCommitKey(e.key)) {
                        commitLrBalance(Number((e.target as HTMLInputElement).value));
                      }
                    }}
                    className="studio-range compact-range"
                  />
                  <div className="lr-scale-row">
                    <span>L</span>
                    <button
                      className={`dur-chip ${state.lrBalanceLevel === 100 ? 'active' : ''}`}
                      disabled={state.hiResAudio}
                      onClick={() => commitLrBalance(100)}
                    >
                      {t.lrCenter}
                    </button>
                    <span>R</span>
                  </div>
                </div>

                <div className="glass-card quick-card">
                  <div className="quick-top">
                    <span>{t.autoPowerOff}</span>
                    <label className="switch-wrap">
                      <input
                        type="checkbox"
                        checked={state.autoPowerOffOn}
                        onChange={(e) =>
                          runCmd(
                            'set_auto_power_off',
                            {
                              enabled: e.target.checked,
                              minutes: state.autoPowerOffMin || 30,
                            },
                            e.target.checked
                              ? t.fbApoOn(state.autoPowerOffMin || 30)
                              : t.fbApoOff,
                          )
                        }
                      />
                      <span className="switch-ui" />
                    </label>
                  </div>
                  <div className="mini-dur-row">
                    <span className="quick-sub">
                      {state.autoPowerOffOn
                        ? t.autoPowerOffOn(state.autoPowerOffMin || 30)
                        : t.autoPowerOffOff}
                    </span>
                    <div className="dur-group">
                      {[15, 30, 60, 120].map((m) => (
                        <button
                          key={m}
                          className={`dur-chip ${(state.autoPowerOffMin || 30) === m ? 'active' : ''}`}
                          onClick={() =>
                            runCmd(
                              'set_auto_power_off',
                              { enabled: true, minutes: m },
                              t.fbApoOn(m),
                            )
                          }
                        >
                          {m}m
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              </div>
            </>
          )}

          {/* ==================== TAB 2: CALL & SMART ==================== */}
          {activeTab === 'call' && (
            <>
              {/* Card 1: Call & Chat Mode */}
              <div className={`glass-card panel-card ${!caps.callSettings ? 'cap-disabled' : ''}`}>
                <div className="card-head">
                  <div className="card-title">
                    <PhoneCall size={15} className="amber-text" />
                    <span>{t.callTitle}</span>
                  </div>
                  <span className="card-hint">
                    {caps.callSettings ? t.callHint : t.capUnsupported}
                  </span>
                </div>

                <label className="inline-toggle" title={t.chatOptimizerTip}>
                  <span>{t.chatOptimizer}</span>
                  <input
                    type="checkbox"
                    disabled={!caps.callSettings}
                    checked={state.chatOptimizerOn}
                    onChange={(e) =>
                      runCmd(
                        'set_chat_optimizer',
                        { enabled: e.target.checked },
                        e.target.checked ? t.fbChatOptOn : t.fbChatOptOff,
                      )
                    }
                  />
                  <span className="switch-ui" />
                </label>

                <div className="tab-grid-2">
                  <div className="slider-box">
                    <div className="slider-head">
                      <span>{t.callListenEq}</span>
                      <span className="mono-val">
                        {t.callListenModes[Math.max(0, Math.min(3, state.callListenEq - 4))]}
                      </span>
                    </div>
                    <div className="va-pills">
                      {t.callListenModes.map((lbl, idx) => {
                        const code = 4 + idx;
                        return (
                          <button
                            key={code}
                            disabled={!caps.callSettings}
                            className={`mini-pill ${state.callListenEq === code ? 'active' : ''}`}
                            onClick={() =>
                              runCmd('set_call_listen_eq', { mode: code }, t.fbCallListen(lbl))
                            }
                          >
                            {lbl}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="slider-box">
                    <div className="slider-head">
                      <span>{t.callVoiceEq}</span>
                      <span className="mono-val">
                        {t.callVoiceModes[Math.max(0, Math.min(3, state.callVoiceEq))]}
                      </span>
                    </div>
                    <div className="va-pills">
                      {t.callVoiceModes.map((lbl, idx) => (
                        <button
                          key={idx}
                          disabled={!caps.callSettings}
                          className={`mini-pill ${state.callVoiceEq === idx ? 'active' : ''}`}
                          onClick={() =>
                            runCmd('set_call_voice_eq', { mode: idx }, t.fbCallVoice(lbl))
                          }
                        >
                          {lbl}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>

                <div className="slider-box">
                  <div className="slider-head">
                    <span className="flex-center">
                      <Mic size={13} className="amber-text" /> {t.callAudioProfile}
                    </span>
                    <span className="mono-val">
                      {t.callProfiles.find((p) => p.id === state.callAudioProfile)?.label ??
                        t.callProfiles[0].label}
                    </span>
                  </div>
                  <div className="va-pills cols-2">
                    {t.callProfiles.map((p) => (
                      <button
                        key={p.id}
                        disabled={!caps.callSettings}
                        className={`mini-pill ${state.callAudioProfile === p.id ? 'active' : ''}`}
                        onClick={() =>
                          runCmd(
                            'set_call_audio_profile',
                            { profile: p.id },
                            t.fbCallProfile(p.label),
                          )
                        }
                      >
                        {p.label}
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              {/* Card 2: Smart Playback & Protection */}
              <div className="glass-card panel-card">
                <div className="card-head">
                  <div className="card-title">
                    <Shield size={15} className="amber-text" />
                    <span>{t.smartTitle}</span>
                  </div>
                  <span className="card-hint">{t.smartAvHint}</span>
                </div>

                <div className="toggle-row-2 no-top-border">
                  <label
                    className={`inline-toggle ${!caps.autoPlayPause ? 'cap-disabled' : ''}`}
                    title={caps.autoPlayPause ? t.autoPlayPauseTip : t.capUnsupported}
                  >
                    <span>{t.autoPlayPause}</span>
                    <input
                      type="checkbox"
                      disabled={!caps.autoPlayPause}
                      checked={state.autoPlayPause}
                      onChange={(e) =>
                        runCmd(
                          'set_auto_play_pause',
                          { enabled: e.target.checked },
                          e.target.checked ? t.fbAutoPlayOn : t.fbAutoPlayOff,
                        )
                      }
                    />
                    <span className="switch-ui" />
                  </label>

                  <label
                    className={`inline-toggle ${!caps.maxVolLimiter ? 'cap-disabled' : ''}`}
                    title={caps.maxVolLimiter ? t.maxVolLimiterTip : t.capUnsupported}
                  >
                    <span>{t.maxVolLimiter}</span>
                    <input
                      type="checkbox"
                      disabled={!caps.maxVolLimiter}
                      checked={state.maxVolLimiter}
                      onChange={(e) =>
                        runCmd(
                          'set_max_vol_limiter',
                          { enabled: e.target.checked },
                          e.target.checked ? t.fbMaxVolOn : t.fbMaxVolOff,
                        )
                      }
                    />
                    <span className="switch-ui" />
                  </label>
                </div>

                <div className={`slider-box ${!caps.smartAudioVideo ? 'cap-disabled' : ''}`}>
                  <div className="slider-head">
                    <span>{t.smartAvLabel}</span>
                    <span className="mono-val">
                      {t.smartAvModes[Math.max(0, Math.min(2, state.smartAudioVideo))]}
                    </span>
                  </div>
                  <div className="segmented-3">
                    {t.smartAvModes.map((lbl, idx) => (
                      <button
                        key={idx}
                        disabled={!caps.smartAudioVideo}
                        className={`seg-btn ${state.smartAudioVideo === idx ? 'active' : ''}`}
                        onClick={() =>
                          runCmd('set_smart_audio_video', { mode: idx }, t.fbSmartAv(lbl))
                        }
                      >
                        {lbl}
                      </button>
                    ))}
                  </div>
                </div>
              </div>

              {/* Card 3: SilentNow */}
              <div className={`glass-card panel-card ${!caps.silentNow ? 'cap-disabled' : ''}`}>
                <div className="card-head">
                  <div className="card-title">
                    <Moon size={15} className="amber-text" />
                    <span>{t.silentNowTitle}</span>
                  </div>
                  <label className="switch-wrap">
                    <input
                      type="checkbox"
                      disabled={!caps.silentNow}
                      checked={state.silentNowOn}
                      onChange={(e) =>
                        runCmd(
                          'set_silent_now',
                          {
                            active: e.target.checked,
                            delayMin: state.silentNowDelayMin,
                            durationMin: state.silentNowDurationMin || 30,
                            ringtone: state.silentNowRingtone,
                          },
                          e.target.checked ? t.fbSilentNowOn : t.fbSilentNowOff,
                        )
                      }
                    />
                    <span className="switch-ui" />
                  </label>
                </div>
                <p className="card-sub-desc">{t.silentNowSub}</p>

                <div className="silent-controls-row">
                  <div className="silent-group">
                    <span className="quick-sub">{t.silentNowDelay}</span>
                    <div className="dur-group">
                      {[0, 15, 30, 60].map((d) => (
                        <button
                          key={d}
                          disabled={!caps.silentNow}
                          className={`dur-chip ${state.silentNowDelayMin === d ? 'active' : ''}`}
                          onClick={() =>
                            runCmd(
                              'set_silent_now',
                              {
                                active: state.silentNowOn,
                                delayMin: d,
                                durationMin: state.silentNowDurationMin || 30,
                                ringtone: state.silentNowRingtone,
                              },
                              `${t.silentNowDelay}: ${d === 0 ? t.nowLabel : `${d}m`}`,
                            )
                          }
                        >
                          {d === 0 ? t.nowLabel : `${d}m`}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div className="silent-group">
                    <span className="quick-sub">{t.silentNowDur}</span>
                    <div className="dur-group">
                      {[15, 30, 60, 120].map((dur) => (
                        <button
                          key={dur}
                          disabled={!caps.silentNow}
                          className={`dur-chip ${(state.silentNowDurationMin || 30) === dur ? 'active' : ''}`}
                          onClick={() =>
                            runCmd(
                              'set_silent_now',
                              {
                                active: state.silentNowOn,
                                delayMin: state.silentNowDelayMin,
                                durationMin: dur,
                                ringtone: state.silentNowRingtone,
                              },
                              `${t.silentNowDur}: ${dur}m`,
                            )
                          }
                        >
                          {dur}m
                        </button>
                      ))}
                    </div>
                  </div>

                  <label className="inline-toggle compact-toggle">
                    <span>{t.silentNowRing}</span>
                    <input
                      type="checkbox"
                      disabled={!caps.silentNow}
                      checked={state.silentNowRingtone}
                      onChange={(e) =>
                        runCmd(
                          'set_silent_now',
                          {
                            active: state.silentNowOn,
                            delayMin: state.silentNowDelayMin,
                            durationMin: state.silentNowDurationMin || 30,
                            ringtone: e.target.checked,
                          },
                          t.silentNowRing,
                        )
                      }
                    />
                    <span className="switch-ui" />
                  </label>
                </div>
              </div>
            </>
          )}

          {/* ==================== TAB 3: DEVICE & CONTROLS ==================== */}
          {activeTab === 'device' && (
            <>
              {/* Card 1: Ear-Cup Gestures */}
              <div className={`glass-card panel-card tab3-card ${!caps.gestures ? 'cap-disabled' : ''}`}>
                <div className="card-head">
                  <div className="card-title">
                    <Hand size={15} className="amber-text" />
                    <span>{t.gestureTitle}</span>
                  </div>
                  <span className="card-hint">
                    {caps.gestures ? t.gestureHint : t.capUnsupported}
                  </span>
                </div>

                <div className="slider-box">
                  <div className="slider-head">
                    <span>{t.leftSingleTap}</span>
                  </div>
                  <div className="gesture-grid">
                    {t.leftAncModes.map((opt) => (
                      <button
                        key={opt.id}
                        disabled={!caps.gestures}
                        className={`seg-btn ${state.leftSingleTapAnc === opt.id ? 'active' : ''}`}
                        onClick={() =>
                          runCmd(
                            'set_headset_gestures',
                            {
                              leftAncAction: opt.id,
                              leftDoubleTalkthru: state.leftDoubleTapTalkthru,
                            },
                            t.fbGestureSaved,
                          )
                        }
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                </div>

                <label className="inline-toggle">
                  <span>{t.leftDoubleTap}</span>
                  <input
                    type="checkbox"
                    disabled={!caps.gestures}
                    checked={state.leftDoubleTapTalkthru}
                    onChange={(e) =>
                      runCmd(
                        'set_headset_gestures',
                        {
                          leftAncAction: state.leftSingleTapAnc,
                          leftDoubleTalkthru: e.target.checked,
                        },
                        t.fbGestureSaved,
                      )
                    }
                  />
                  <span className="switch-ui" />
                </label>

                <div className="right-cup-note">{t.rightCupSummary}</div>
              </div>

              {/* Card 2: Voice Prompts */}
              <div className={`glass-card panel-card tab3-card ${!caps.voicePrompts ? 'cap-disabled' : ''}`}>
                <div className="card-head">
                  <div className="card-title">
                    {state.voicePromptOn ? (
                      <Volume2 size={15} className="amber-text" />
                    ) : (
                      <VolumeX size={15} className="amber-text" />
                    )}
                    <span>{t.voicePromptTitle}</span>
                  </div>
                  <span className="card-hint">
                    {caps.voicePrompts ? '' : t.capUnsupported}
                  </span>
                </div>

                <div className="tab-grid-2">
                  <label className="inline-toggle">
                    <span>{t.voicePromptSwitch}</span>
                    <input
                      type="checkbox"
                      disabled={!caps.voicePrompts}
                      checked={state.voicePromptOn}
                      onChange={(e) =>
                        runCmd(
                          'set_voice_prompt',
                          { enabled: e.target.checked },
                          e.target.checked ? t.fbVoicePromptOn : t.fbVoicePromptOff,
                        )
                      }
                    />
                    <span className="switch-ui" />
                  </label>

                  <div className="slider-box">
                    <div className="slider-head">
                      <span>{t.voicePromptSlot}</span>
                      <span className="mono-val">#{state.voicePromptLang}</span>
                    </div>
                    <div className="va-pills cols-2">
                      {t.voicePromptSlotNames.map((lbl, idx) => (
                        <button
                          key={idx}
                          disabled={!caps.voicePrompts}
                          className={`mini-pill ${state.voicePromptLang === idx ? 'active' : ''}`}
                          onClick={() =>
                            runCmd('set_voice_prompt_lang', { idx }, t.fbVoicePromptLang(lbl))
                          }
                        >
                          {lbl}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              </div>

              {/* Card 3: Firmware Identity, Live Capabilities & Maintenance */}
              <div className="glass-card panel-card tab3-card">
                <div className="card-head">
                  <div className="card-title">
                    <Cpu size={15} className="amber-text" />
                    <span>{t.fwCompatTitle}</span>
                  </div>
                </div>

                <div className="fw-meta-grid">
                  <div className="fw-meta-box">
                    <span className="quick-sub">{t.fwSku}</span>
                    <span className="mono-val">{state.sku}</span>
                  </div>
                  <div className="fw-meta-box">
                    <span className="quick-sub">{t.fwHeadset}</span>
                    <span className="mono-val">{state.firmwareHeadset}</span>
                  </div>
                  <div className="fw-meta-box">
                    <span className="quick-sub">{t.fwDongle}</span>
                    <span className="mono-val">{state.firmwareDongle}</span>
                  </div>
                  <div className="fw-meta-box">
                    <span className="quick-sub">{t.fwPeqSlot}</span>
                    <span className="mono-val">#{state.peqActiveSlot || 1}</span>
                  </div>
                </div>

                <div className="cap-grid">
                  {capEntries.map((c) => (
                    <span
                      key={c.key}
                      className={`cap-pill ${c.supported ? 'ok' : 'na'}`}
                    >
                      <span className="cap-dot" />
                      {c.label}
                    </span>
                  ))}
                </div>

                <div className="maint-row">
                  <button
                    className="maint-btn"
                    onClick={() => runCmd('pair_bluetooth', undefined, t.fbPairBt)}
                  >
                    <Bluetooth size={13} />
                    <span>{t.btnPairBt}</span>
                  </button>

                  <button
                    className={`maint-btn ${confirmPowerOff ? 'warn' : ''}`}
                    onClick={() => {
                      if (!confirmPowerOff) {
                        armConfirm('power');
                      } else {
                        setConfirmPowerOff(false);
                        runCmd('power_off_headset', undefined, t.fbPowerOff);
                      }
                    }}
                  >
                    <Power size={13} />
                    <span>{confirmPowerOff ? t.btnPowerOffConfirm : t.btnPowerOff}</span>
                  </button>

                  <button
                    className={`maint-btn ${confirmReset ? 'danger' : ''}`}
                    onClick={() => {
                      if (!confirmReset) {
                        armConfirm('reset');
                      } else {
                        setConfirmReset(false);
                        runCmd('factory_reset_headset', undefined, t.fbFactoryReset);
                      }
                    }}
                  >
                    <RotateCcw size={13} />
                    <span>{confirmReset ? t.btnFactoryResetConfirm : t.btnFactoryReset}</span>
                  </button>
                </div>

                <div className="sys-row">
                  <label className="inline-toggle sys-toggle" title={t.autostartTip}>
                    <span>{t.autostartLabel}</span>
                    <input
                      type="checkbox"
                      checked={autostartEnabled}
                      onChange={(e) => handleToggleAutostart(e.target.checked)}
                    />
                    <span className="switch-ui" />
                  </label>

                  <div className="sys-actions">
                    <button className="maint-btn compact" onClick={handleOpenLogs}>
                      <FolderOpen size={13} />
                      <span>{t.btnOpenLogs}</span>
                    </button>
                    <button className="maint-btn compact" onClick={handleCopyDiagnostics}>
                      <ClipboardCopy size={13} />
                      <span>{t.btnCopyDiag}</span>
                    </button>
                  </div>
                </div>
              </div>
            </>
          )}
        </section>
      </main>

      {/* Live Hardware ACK / Error Feedback Pill */}
      {feedback && (
        <div className={`cmd-feedback ${feedback.ok ? 'ok' : 'err'}`}>
          {feedback.ok ? <CheckCircle2 size={14} /> : <AlertCircle size={14} />}
          <span>{feedback.text}</span>
        </div>
      )}
    </div>
  );
};

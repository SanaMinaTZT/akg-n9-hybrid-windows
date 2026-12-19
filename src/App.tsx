import React, { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ConnectToast } from './components/ConnectToast';
import { MainConsole } from './components/MainConsole';
import { TrayFlyout } from './components/TrayFlyout';
import { Lang, loadSavedColor, loadSavedLang, saveLang } from './i18n';
import { DEFAULT_STATE, DeviceState, ToastPayload } from './types';

export const App: React.FC = () => {
  const [label] = useState<string>(() => getCurrentWindow().label);
  const [state, setState] = useState<DeviceState>(DEFAULT_STATE);
  const [lang, setLang] = useState<Lang>(() => loadSavedLang());
  const [refreshing, setRefreshing] = useState(false);
  const [toastAnimKey, setToastAnimKey] = useState(0);
  const [toastKind, setToastKind] = useState<'connect' | 'low-battery'>('connect');
  const [toastThreshold, setToastThreshold] = useState<number | null>(null);
  const draggingRef = useRef(false);

  const setDragging = useCallback((active: boolean) => {
    draggingRef.current = active;
  }, []);

  const toggleLang = useCallback(async () => {
    const next: Lang = lang === 'zh' ? 'en' : 'zh';
    setLang(next);
    saveLang(next);
    document.documentElement.lang = next === 'en' ? 'en' : 'zh-CN';
    try {
      await invoke('set_language', { lang: next });
    } catch (err) {
      console.error('set_language failed:', err);
    }
  }, [lang]);

  const refresh = useCallback(async (forceRefresh = true): Promise<boolean> => {
    setRefreshing(true);
    try {
      const next = await invoke<DeviceState>('get_device_state', { forceRefresh });
      if (next) setState(next);
      return true;
    } catch (err) {
      console.error('get_device_state failed:', err);
      return false;
    } finally {
      setRefreshing(false);
    }
  }, []);

  useEffect(() => {
    // Sync saved language & manual color override to Rust backend from main window once
    const initialLang = loadSavedLang();
    document.documentElement.lang = initialLang === 'en' ? 'en' : 'zh-CN';
    if (label === 'main') {
      invoke('set_language', { lang: initialLang }).catch(() => {});
      const savedColor = loadSavedColor();
      if (savedColor === 'black' || savedColor === 'white') {
        invoke('set_color_override', { color: savedColor }).catch(() => {});
      }
    }
    // Read cached state immediately without triggering 4x simultaneous USB HID polls on startup
    refresh(false);

    const unlistenState = listen<DeviceState>('akg://state', (ev) => {
      // Never overwrite local slider/EQ drag state mid-gesture from the 2.5s background poll
      if (!draggingRef.current) {
        setState(ev.payload);
      }
    });
    const unlistenToast = listen<ToastPayload>('akg://toast-show', (ev) => {
      setState(ev.payload);
      setToastKind(ev.payload.kind === 'low-battery' ? 'low-battery' : 'connect');
      setToastThreshold(ev.payload.batteryThreshold ?? null);
      setToastAnimKey((k) => k + 1);
    });
    const unlistenLang = listen<string>('akg://lang', (ev) => {
      const next: Lang = ev.payload === 'en' ? 'en' : 'zh';
      setLang(next);
      saveLang(next);
      document.documentElement.lang = next === 'en' ? 'en' : 'zh-CN';
    });
    return () => {
      unlistenState.then((fn) => fn()).catch(() => {});
      unlistenToast.then((fn) => fn()).catch(() => {});
      unlistenLang.then((fn) => fn()).catch(() => {});
    };
  }, [label, refresh]);

  if (label === 'flyout') {
    return (
      <TrayFlyout
        state={state}
        setState={setState}
        lang={lang}
        onDragStateChange={setDragging}
      />
    );
  }
  if (label === 'toast') {
    return (
      <ConnectToast
        state={state}
        animKey={toastAnimKey}
        lang={lang}
        kind={toastKind}
        batteryThreshold={toastThreshold}
      />
    );
  }
  return (
    <MainConsole
      state={state}
      setState={setState}
      lang={lang}
      onToggleLang={toggleLang}
      refreshing={refreshing}
      onRefresh={() => refresh(true)}
      onDragStateChange={setDragging}
    />
  );
};

export default App;

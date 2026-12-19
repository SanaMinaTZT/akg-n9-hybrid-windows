export interface ConnectedPeer {
  name: string;
  mac: string;
  connected: boolean;
  active: boolean;
}

export interface FirmwareCapabilities {
  hiRes: boolean;
  adaptiveAnc: boolean;
  autoComp: boolean;
  autoPlayPause: boolean;
  maxVolLimiter: boolean;
  smartAudioVideo: boolean;
  silentNow: boolean;
  callSettings: boolean;
  voicePrompts: boolean;
  personiFi: boolean;
  gestures: boolean;
}

export interface DeviceState {
  donglePresent: boolean;
  headsetConnected: boolean;
  connectionMode: 'dongle' | 'bluetooth' | 'none';
  modelName: string;
  sku: string;
  firmwareDongle: string;
  firmwareHeadset: string;
  color: 'black' | 'white';
  colorAuto: boolean;
  battery: number | null;
  // Ambient Sound Control
  ancMode: 'anc' | 'ambient' | 'talkthru' | 'off';
  ancLevel: number;
  adaptiveAnc: boolean;
  autoCompensation: boolean;
  voiceAwareOn: boolean;
  voiceAwareLevel: number;
  // Audio & EQ
  eqPresetId: number;
  eqGains: number[];
  peqActiveSlot: number;
  hiResAudio: boolean;
  spatial3dOn: boolean;
  spatial3dMode: number;
  lowVolEq: boolean;
  personiFiOn: boolean;
  // Smart Playback & Protection
  smartTalkOn: boolean;
  smartTalkSec: number;
  lrBalanceOn: boolean;
  lrBalanceLevel: number;
  autoPowerOffOn: boolean;
  autoPowerOffMin: number;
  autoPlayPause: boolean;
  maxVolLimiter: boolean;
  smartAudioVideo: number; // 0=Normal, 1=Audio, 2=Video
  // SilentNow
  silentNowOn: boolean;
  silentNowDelayMin: number;
  silentNowDurationMin: number;
  silentNowRingtone: boolean;
  // Call / Chat Settings
  chatOptimizerOn: boolean;
  callAudioProfile: number; // 8=Entertainment, 9=Call
  callListenEq: number; // 4=Off, 5=Natural, 6=Treble+, 7=Bass+
  callVoiceEq: number; // 0=Off, 1=Natural, 2=Powerful, 3=Bright
  micGainLevel: number;
  // Voice Prompts & Gestures
  voicePromptOn: boolean;
  voicePromptLang: number;
  leftSingleTapAnc: number; // 11=ANC+AA, 9=ANC+AA+Off, 12=ANC+Off, 13=AA+Off
  leftDoubleTapTalkthru: boolean;
  // Sources
  activeSource: 'dongle' | 'bluetooth' | 'aux';
  auxAvailable: boolean;
  focusLock24g: boolean;
  pairedDevices: ConnectedPeer[];
  latencyMs: number;
  capabilities: FirmwareCapabilities;
}

export interface ToastPayload extends DeviceState {
  kind?: 'connect' | 'low-battery';
  batteryThreshold?: number | null;
}

export interface EqPreset {
  id: number;
  name: string;
  shortName: string;
  gains: number[]; // 10 bands: 32, 64, 125, 250, 500, 1k, 2k, 4k, 8k, 16k
}

export const EQ_FREQS = ['32Hz', '64Hz', '125Hz', '250Hz', '500Hz', '1kHz', '2kHz', '4kHz', '8kHz', '16kHz'];

// Exact AKG N9 Hybrid presets from official standard_preset_eq.json + akg_product_feature.json
export const AKG_N9_PRESETS: EqPreset[] = [
  { id: 7, name: 'STUDIO', shortName: 'Studio', gains: [-2, -1, -1, -0.5, 0, 0, 0, 0, 0, 0] },
  { id: 1, name: 'JAZZ', shortName: 'Jazz', gains: [4, 3, 1, 2.5, -1.5, -1.5, 0, 1, 3, 4] },
  { id: 3, name: 'BASS', shortName: 'Bass', gains: [4, 4, 3, 2.5, 0.5, 0, 0, 0, 0, 0] },
  { id: 6, name: 'CLUB', shortName: 'Club', gains: [2, 1.5, 1, 0, 0, 0, 0, 1, 1, 2] },
  { id: 2, name: 'VOCAL', shortName: 'Vocal', gains: [-1.5, -3, -3, 1, 3.5, 3.5, 3, 1.5, 0, -1.5] },
  { id: 9, name: 'EXTREME BASS', shortName: 'X-Bass', gains: [4, 4.5, 4.5, 3.5, -1, 0, 0, 2, 2, 0] },
  { id: -1, name: 'OFF', shortName: 'Flat', gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
];

export const DEFAULT_CAPABILITIES: FirmwareCapabilities = {
  hiRes: true,
  adaptiveAnc: true,
  autoComp: true,
  autoPlayPause: true,
  maxVolLimiter: true,
  smartAudioVideo: true,
  silentNow: true,
  callSettings: true,
  voicePrompts: true,
  personiFi: true,
  gestures: true,
};

export const DEFAULT_STATE: DeviceState = {
  donglePresent: false,
  headsetConnected: false,
  connectionMode: 'none',
  modelName: 'AKG N9 Hybrid',
  sku: '--',
  firmwareDongle: '--',
  firmwareHeadset: '--',
  color: 'black',
  colorAuto: false,
  battery: null,
  ancMode: 'anc',
  ancLevel: 7,
  adaptiveAnc: false,
  autoCompensation: false,
  voiceAwareOn: false,
  voiceAwareLevel: 2,
  eqPresetId: 7,
  eqGains: [-2, -1, -1, -0.5, 0, 0, 0, 0, 0, 0],
  peqActiveSlot: 1,
  hiResAudio: true,
  spatial3dOn: false,
  spatial3dMode: 1,
  lowVolEq: false,
  personiFiOn: false,
  smartTalkOn: false,
  smartTalkSec: 5,
  lrBalanceOn: false,
  lrBalanceLevel: 100,
  autoPowerOffOn: false,
  autoPowerOffMin: 30,
  autoPlayPause: true,
  maxVolLimiter: false,
  smartAudioVideo: 0,
  silentNowOn: false,
  silentNowDelayMin: 0,
  silentNowDurationMin: 30,
  silentNowRingtone: true,
  chatOptimizerOn: false,
  callAudioProfile: 8,
  callListenEq: 5,
  callVoiceEq: 1,
  micGainLevel: 0,
  voicePromptOn: true,
  voicePromptLang: 0,
  leftSingleTapAnc: 11,
  leftDoubleTapTalkthru: true,
  activeSource: 'dongle',
  auxAvailable: false,
  focusLock24g: false,
  pairedDevices: [],
  latencyMs: 15,
  capabilities: DEFAULT_CAPABILITIES,
};

export type ClipKind = "text" | "link" | "code" | "color" | "image" | "file";
export type CategoryFilter = "all" | ClipKind | "favorites";

export type SensitiveKind =
  | "ethereum"
  | "bitcoin"
  | "tron"
  | "solana"
  | "litecoin"
  | "bankCard";

export type PanelPosition =
  | "nearMouse"
  | "nearTray"
  | "center"
  | "dockRight"
  | "dockBottom";

export type AppAppearance = "system" | "light" | "dark";
export type AppLanguage = "zh-hans" | "en";

export interface SourceApp {
  processName?: string | null;
  displayName?: string | null;
  exePath?: string | null;
}

export interface ImageRef {
  name: string;
  width: number;
  height: number;
}

export interface ColorInfo {
  hex: string;
  r: number;
  g: number;
  b: number;
  a: number;
  rgbString: string;
  isDark: boolean;
}

export interface SensitiveInfo {
  kind: SensitiveKind;
  normalized: string;
  tampered: boolean;
  originalValue?: string | null;
}

export interface ClipItemView {
  id: string;
  kind: ClipKind;
  text?: string | null;
  image?: ImageRef | null;
  filePaths: string[];
  source?: SourceApp | null;
  createdAt: string;
  isFavorite: boolean;
  contentHash: string;
  rtf?: string | null;
  html?: string | null;
  codeLanguage?: string | null;
  colorInfo?: ColorInfo | null;
  linkTitle?: string | null;
  linkDomain?: string | null;
  sensitive?: SensitiveInfo | null;
  translations: Record<string, string>;
  filesExist: boolean[];
  isOnClothesline: boolean;
  isCurrentlyGuarded: boolean;
  imageDataUrl?: string | null;
}

export interface HotkeySettings {
  panel: string;
  imageGrid: string;
  screenshot: string;
  clothesline: string;
}

export interface LlmConfig {
  presetId: string;
  baseUrl: string;
  model: string;
  targetLanguage: string;
  hasApiKey: boolean;
}

export interface AppSettings {
  appearance: AppAppearance;
  language: AppLanguage;
  panelPosition: PanelPosition;
  floatingPosition: PanelPosition;
  maxHistoryCount: number;
  defaultPastePlain: boolean;
  ignoreSecrets: boolean;
  ignoredApps: string[];
  launchAtLogin: boolean;
  checkUpdates: boolean;
  recordingPaused: boolean;
  addressGuardEnabled: boolean;
  guardedKinds: SensitiveKind[];
  verifyBeforePaste: boolean;
  clotheslineEnabled: boolean;
  clotheslineIds: string[];
  hotkeys: HotkeySettings;
  llm: LlmConfig;
  hasCompletedOnboarding: boolean;
}

export interface TamperAlert {
  id: string;
  kind: SensitiveKind;
  originalValue: string;
  originalText: string;
  replacementValue: string;
  replacementText: string;
  sourceApp?: string | null;
  detectedAt: string;
  elapsedMs: number;
  tamperedItemId?: string | null;
}

export interface SecurityLogEntry {
  id: string;
  timestamp: string;
  kind: SensitiveKind;
  originalPreview: string;
  replacementPreview: string;
  resolution: string;
  sourceApp?: string | null;
}

export interface PanelStatePayload {
  items: ClipItemView[];
  totalCount: number;
  settings: AppSettings;
  targetAppName?: string | null;
  activeTamper?: TamperAlert | null;
  canUndoDelete: boolean;
  vaultPath: string;
}

export interface TextPickToken {
  index: number;
  text: string;
  kind: "word" | "entity" | "punctuation";
  lineBreaksBefore: number;
  start: number;
  end: number;
}

export interface LlmPresetInfo {
  id: string;
  nameZh: string;
  nameEn: string;
  defaultBaseUrl: string;
  suggestedModel: string;
  isLocal: boolean;
}

export interface OcrBlock {
  id: number;
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
  lineHeight: number;
  bgColor: string;
  fgColor: string;
  isSolidBg: boolean;
  skippedSecret: boolean;
}

export interface OcrResult {
  fullText: string;
  blocks: OcrBlock[];
  languageUsed: string;
  imageWidth: number;
  imageHeight: number;
}

export interface TranslatedOcrBlock {
  id: number;
  original: string;
  translated: string;
  x: number;
  y: number;
  width: number;
  height: number;
  lineHeight: number;
  bgColor: string;
  fgColor: string;
  isSolidBg: boolean;
}


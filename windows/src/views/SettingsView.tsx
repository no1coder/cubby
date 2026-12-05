import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Sliders,
  History,
  Camera,
  Languages,
  ShieldAlert,
  Lock,
  Info,
  FolderOpen,
  Trash2,
  Check,
  TestTube2,
  RefreshCw,
  Loader2,
  PlugZap,
  AlertCircle,
} from "lucide-react";
import {
  AppAppearance,
  AppLanguage,
  AppSettings,
  LlmPresetInfo,
  PanelPosition,
  PanelStatePayload,
  SecurityLogEntry,
  SensitiveKind,
} from "../types";
import { sensitiveKindLabel } from "../i18n";

type SettingsTab = "general" | "history" | "screenshot" | "translation" | "security" | "privacy" | "about";

const ALL_KINDS: SensitiveKind[] = ["ethereum", "bitcoin", "tron", "solana", "litecoin", "bankCard"];

export const SettingsView: React.FC = () => {
  const params = new URLSearchParams(window.location.search);
  const initialTab = (params.get("tab") as SettingsTab) || "general";
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [vaultPath, setVaultPath] = useState("");
  const [presets, setPresets] = useState<LlmPresetInfo[]>([]);
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [keySaved, setKeySaved] = useState(false);
  const [fetchedModels, setFetchedModels] = useState<string[]>([]);
  const [modelFilter, setModelFilter] = useState("");
  const [fetchingModels, setFetchingModels] = useState(false);
  const [modelsError, setModelsError] = useState<string | null>(null);
  const [testingConn, setTestingConn] = useState(false);
  const [connResult, setConnResult] = useState<{ ok: boolean; message: string } | null>(null);
  const [secLog, setSecLog] = useState<SecurityLogEntry[]>([]);
  const [newIgnoredApp, setNewIgnoredApp] = useState("");

  const loadAll = () => {
    invoke<PanelStatePayload>("get_panel_state").then((p) => {
      setSettings(p.settings);
      setVaultPath(p.vaultPath);
    });
    invoke<string | null>("get_pending_settings_tab").then((pending) => {
      if (pending) setTab(pending as SettingsTab);
    });
    invoke<LlmPresetInfo[]>("get_llm_presets").then(setPresets);
    invoke<SecurityLogEntry[]>("get_security_log").then(setSecLog);
  };

  useEffect(() => {
    loadAll();
    const un1 = listen<string>("cubby://settings-tab", (e) => setTab(e.payload as SettingsTab));
    const un2 = listen<PanelStatePayload>("cubby://state-updated", (e) => {
      setSettings(e.payload.settings);
      invoke<SecurityLogEntry[]>("get_security_log").then(setSecLog);
    });
    return () => {
      un1.then((f) => f());
      un2.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (!settings) return;
    const isDark =
      settings.appearance === "dark" ||
      (settings.appearance === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
    document.documentElement.setAttribute("data-theme", isDark ? "dark" : "light");
  }, [settings?.appearance]);

  if (!settings) return null;
  const isEn = settings.language === "en";

  const save = (patch: Partial<AppSettings>) => {
    const next = { ...settings, ...patch };
    setSettings(next);
    invoke("update_settings", { newSettings: next });
  };

  const navItems: { id: SettingsTab; label: string; icon: React.ReactNode }[] = [
    { id: "general", label: isEn ? "General" : "通用", icon: <Sliders size={15} /> },
    { id: "history", label: isEn ? "History" : "历史记录", icon: <History size={15} /> },
    { id: "screenshot", label: isEn ? "Screenshot" : "截图与标注", icon: <Camera size={15} /> },
    { id: "translation", label: isEn ? "Translation" : "AI 翻译", icon: <Languages size={15} /> },
    { id: "security", label: isEn ? "Address Guard" : "剪贴板安全", icon: <ShieldAlert size={15} /> },
    { id: "privacy", label: isEn ? "Privacy" : "隐私与加密", icon: <Lock size={15} /> },
    { id: "about", label: isEn ? "About" : "关于 Cubby", icon: <Info size={15} /> },
  ];

  return (
    <div className="settings-shell">
      <div className="settings-sidebar">
        <div style={{ display: "flex", alignItems: "center", gap: 10, padding: "4px 10px 16px" }}>
          <img src="/icon.png" alt="Cubby" width={28} height={28} style={{ borderRadius: 7 }} />
          <div>
            <div style={{ fontSize: 14, fontWeight: 700 }}>Cubby</div>
            <div style={{ fontSize: 11, color: "var(--text-muted)" }}>for Windows</div>
          </div>
        </div>
        {navItems.map((n) => (
          <button
            key={n.id}
            className={`settings-nav-item ${tab === n.id ? "active" : ""}`}
            onClick={() => setTab(n.id)}
          >
            {n.icon}
            <span>{n.label}</span>
          </button>
        ))}
      </div>

      <div className="settings-content thin-scrollbar">
        {tab === "general" && (
          <>
            <h2 style={{ marginTop: 0, fontSize: 18 }}>{isEn ? "General" : "通用"}</h2>
            <div className="settings-group">
              <div className="settings-row">
                <span>{isEn ? "Appearance" : "外观主题"}</span>
                <select
                  className="settings-input"
                  value={settings.appearance}
                  onChange={(e) => save({ appearance: e.target.value as AppAppearance })}
                >
                  <option value="system">{isEn ? "Follow System" : "跟随系统"}</option>
                  <option value="light">{isEn ? "Light" : "浅色"}</option>
                  <option value="dark">{isEn ? "Dark" : "深色"}</option>
                </select>
              </div>
              <div className="settings-row">
                <span>{isEn ? "Interface Language" : "界面语言"}</span>
                <select
                  className="settings-input"
                  value={settings.language}
                  onChange={(e) => save({ language: e.target.value as AppLanguage })}
                >
                  <option value="zh-hans">简体中文</option>
                  <option value="en">English</option>
                </select>
              </div>
              <div className="settings-row">
                <span>{isEn ? "Panel Position" : "面板位置"}</span>
                <select
                  className="settings-input"
                  value={settings.panelPosition}
                  onChange={(e) => {
                    const p = e.target.value as PanelPosition;
                    const isFloat = p === "nearMouse" || p === "nearTray" || p === "center";
                    save({
                      panelPosition: p,
                      floatingPosition: isFloat ? p : settings.floatingPosition,
                    });
                  }}
                >
                  <option value="nearMouse">{isEn ? "Near Mouse" : "鼠标旁（浮动）"}</option>
                  <option value="nearTray">{isEn ? "Near System Tray" : "任务栏托盘附近"}</option>
                  <option value="center">{isEn ? "Screen Center" : "屏幕中央"}</option>
                  <option value="dockRight">{isEn ? "Dock Right" : "固定右侧整高侧栏"}</option>
                  <option value="dockBottom">{isEn ? "Dock Bottom" : "固定底部横向卡片条"}</option>
                </select>
              </div>
              <div className="settings-row">
                <span>{isEn ? "Launch at Windows Startup" : "开机自动启动"}</span>
                <input
                  type="checkbox"
                  checked={settings.launchAtLogin}
                  onChange={(e) => save({ launchAtLogin: e.target.checked })}
                />
              </div>
              <div className="settings-row">
                <span>{isEn ? "Enable Clothesline" : "启用顶部晾衣绳"}</span>
                <input
                  type="checkbox"
                  checked={settings.clotheslineEnabled}
                  onChange={(e) => save({ clotheslineEnabled: e.target.checked })}
                />
              </div>
            </div>

            <h3 style={{ fontSize: 14, marginBottom: 8 }}>{isEn ? "Global Shortcuts" : "全局快捷键"}</h3>
            <div className="settings-group">
              {(
                [
                  ["panel", isEn ? "Open Clipboard Panel" : "打开剪贴板面板"],
                  ["imageGrid", isEn ? "Images Only Grid" : "只看图片网格"],
                  ["screenshot", isEn ? "Screenshot & Annotate" : "截图与标注"],
                  ["clothesline", isEn ? "Show / Hide Clothesline" : "显示 / 收起晾衣绳"],
                ] as const
              ).map(([key, label]) => (
                <div key={key} className="settings-row">
                  <span>{label}</span>
                  <input
                    className="settings-input"
                    style={{ width: 170, fontFamily: "var(--font-mono)" }}
                    value={settings.hotkeys[key]}
                    onChange={(e) =>
                      save({ hotkeys: { ...settings.hotkeys, [key]: e.target.value } })
                    }
                  />
                </div>
              ))}
            </div>
          </>
        )}

        {tab === "history" && (
          <>
            <h2 style={{ marginTop: 0, fontSize: 18 }}>{isEn ? "History" : "历史记录"}</h2>
            <div className="settings-group">
              <div className="settings-row">
                <span>{isEn ? "Maximum history items (50–2000)" : "最大历史条数（50–2000，收藏不受限）"}</span>
                <input
                  type="number"
                  min={50}
                  max={2000}
                  step={50}
                  className="settings-input"
                  style={{ width: 100 }}
                  value={settings.maxHistoryCount}
                  onChange={(e) =>
                    save({ maxHistoryCount: Math.max(50, Math.min(2000, Number(e.target.value) || 500)) })
                  }
                />
              </div>
              <div className="settings-row">
                <span>{isEn ? "Paste as plain text by default" : "默认以纯文本粘贴（Shift+Enter 切换）"}</span>
                <input
                  type="checkbox"
                  checked={settings.defaultPastePlain}
                  onChange={(e) => save({ defaultPastePlain: e.target.checked })}
                />
              </div>
              <div className="settings-row">
                <div>
                  <div>{isEn ? "Encrypted Vault Directory" : "本地加密数据目录"}</div>
                  <div style={{ fontSize: 11, color: "var(--text-muted)", marginTop: 2 }}>{vaultPath}</div>
                </div>
                <button className="pill-btn secondary" onClick={() => invoke("open_vault_folder")}>
                  <FolderOpen size={13} /> {isEn ? "Open Folder" : "打开目录"}
                </button>
              </div>
            </div>

            <div className="settings-group">
              <div className="settings-row">
                <span>{isEn ? "Clear non-favorite history" : "清空非收藏历史记录"}</span>
                <button
                  className="pill-btn danger"
                  onClick={() => invoke("clear_history", { keepFavorites: true })}
                >
                  <Trash2 size={13} /> {isEn ? "Clear History" : "清空历史"}
                </button>
              </div>
            </div>
          </>
        )}

        {tab === "screenshot" && (
          <>
            <h2 style={{ marginTop: 0, fontSize: 18 }}>{isEn ? "Screenshot & Annotation" : "截图与标注"}</h2>
            <div className="settings-group">
              <div className="settings-row">
                <div>
                  <div style={{ fontWeight: 600 }}>{isEn ? "Capture Screen Now" : "立即截图并标注"}</div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)", marginTop: 3 }}>
                    {isEn
                      ? "Freeze screen, drag to select region, annotate with arrows/mosaic/text/numbers, copy & save to Cubby history, or pin to screen."
                      : "冻结屏幕画面，拖拽框选区域，支持矩形/椭圆/箭头/画笔/荧光笔/马赛克/文字/序号标注，支持取色（C）、保存 PNG 及贴到屏幕。"}
                  </div>
                </div>
                <button className="pill-btn primary" onClick={() => invoke("start_screenshot")}>
                  <Camera size={13} /> {isEn ? "Start Screenshot" : "开始截图"}
                </button>
              </div>
            </div>
          </>
        )}

        {tab === "translation" && (
          <>
            <h2 style={{ marginTop: 0, fontSize: 18 }}>
              {isEn ? "AI Translation (OpenAI-Compatible LLM)" : "AI 翻译（兼容 OpenAI 接口）"}
            </h2>
            <div className="settings-group">
              <div className="settings-row">
                <span>{isEn ? "Provider Preset" : "大模型服务商预设"}</span>
                <select
                  className="settings-input"
                  value={settings.llm.presetId}
                  onChange={(e) => {
                    const preset = presets.find((p) => p.id === e.target.value);
                    setFetchedModels([]);
                    setModelsError(null);
                    setConnResult(null);
                    setModelFilter("");
                    save({
                      llm: {
                        ...settings.llm,
                        presetId: e.target.value,
                        baseUrl: preset?.defaultBaseUrl || "",
                        model: preset?.suggestedModel || "",
                      },
                    });
                  }}
                >
                  {presets.map((p) => (
                    <option key={p.id} value={p.id}>
                      {isEn ? p.nameEn : p.nameZh}
                    </option>
                  ))}
                </select>
              </div>
              <div className="settings-row">
                <span>Base URL</span>
                <input
                  className="settings-input"
                  style={{ width: 320 }}
                  placeholder="https://api.openai.com/v1"
                  value={settings.llm.baseUrl}
                  onChange={(e) => {
                    setModelsError(null);
                    save({ llm: { ...settings.llm, baseUrl: e.target.value } });
                  }}
                />
              </div>
              <div className="settings-row">
                <div>
                  <div>API Key</div>
                  <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                    {settings.llm.hasApiKey
                      ? isEn
                        ? "Protected via Windows DPAPI"
                        : "已使用 Windows DPAPI 加密保存"
                      : isEn
                      ? "Not configured (optional for local Ollama)"
                      : "未配置（本机 Ollama 可留空）"}
                  </div>
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  <input
                    type="password"
                    className="settings-input"
                    style={{ width: 220 }}
                    placeholder={settings.llm.hasApiKey ? "••••••••••••" : "sk-..."}
                    value={apiKeyInput}
                    onChange={(e) => setApiKeyInput(e.target.value)}
                  />
                  <button
                    className="pill-btn primary"
                    onClick={async () => {
                      const rawKey = apiKeyInput.trim();
                      try {
                        await invoke("save_llm_api_key", {
                          presetId: settings.llm.presetId,
                          apiKey: rawKey,
                        });
                        setApiKeyInput("");
                        setKeySaved(true);
                        setTimeout(() => setKeySaved(false), 1800);
                        // Auto-fetch available models right after saving API Key!
                        if (rawKey && settings.llm.baseUrl.trim()) {
                          setFetchingModels(true);
                          setModelsError(null);
                          try {
                            const list = await invoke<string[]>("fetch_llm_models", {
                              baseUrl: settings.llm.baseUrl,
                              presetId: settings.llm.presetId,
                              apiKeyOverride: rawKey,
                            });
                            setFetchedModels(list);
                            if (!settings.llm.model.trim() && list.length > 0) {
                              save({ llm: { ...settings.llm, model: list[0], hasApiKey: true } });
                            }
                          } catch (err) {
                            setModelsError(String(err));
                          } finally {
                            setFetchingModels(false);
                          }
                        }
                      } catch (err) {
                        setModelsError(String(err));
                      }
                    }}
                  >
                    {keySaved ? <Check size={13} /> : isEn ? "Save" : "保存"}
                  </button>
                </div>
              </div>

              {/* Model Selection & Fetch Available Models */}
              <div className="settings-row" style={{ flexDirection: "column", alignItems: "stretch", gap: 8 }}>
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
                  <div>
                    <div>{isEn ? "Model" : "模型名称"}</div>
                    <div style={{ fontSize: 11, color: "var(--text-muted)" }}>
                      {fetchedModels.length > 0
                        ? isEn
                          ? `${fetchedModels.length} models loaded from provider`
                          : `已从服务商拉取 ${fetchedModels.length} 个可用模型`
                        : isEn
                        ? "Fetch models from /models or enter a model ID manually"
                        : "点击拉取自动获取可用模型列表，或手动输入模型名"}
                    </div>
                  </div>
                  <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                    <input
                      className="settings-input"
                      style={{ width: 200 }}
                      placeholder={isEn ? "e.g. deepseek-chat" : "例如 deepseek-chat"}
                      value={settings.llm.model}
                      onChange={(e) => save({ llm: { ...settings.llm, model: e.target.value } })}
                    />
                    <button
                      type="button"
                      className="pill-btn secondary"
                      data-testid="fetch-models-btn"
                      disabled={fetchingModels}
                      onClick={async () => {
                        setFetchingModels(true);
                        setModelsError(null);
                        setConnResult(null);
                        try {
                          const typedKey = apiKeyInput.trim();
                          if (typedKey) {
                            await invoke("save_llm_api_key", {
                              presetId: settings.llm.presetId,
                              apiKey: typedKey,
                            });
                            setApiKeyInput("");
                          }
                          const list = await invoke<string[]>("fetch_llm_models", {
                            baseUrl: settings.llm.baseUrl,
                            presetId: settings.llm.presetId,
                            apiKeyOverride: typedKey || null,
                          });
                          setFetchedModels(list);
                          if (list.length > 0 && (!settings.llm.model.trim() || !list.includes(settings.llm.model))) {
                            if (!settings.llm.model.trim()) {
                              save({ llm: { ...settings.llm, model: list[0] } });
                            }
                          }
                        } catch (err) {
                          setModelsError(String(err));
                        } finally {
                          setFetchingModels(false);
                        }
                      }}
                    >
                      {fetchingModels ? <Loader2 size={13} className="spin" /> : <RefreshCw size={13} />}
                      {fetchingModels
                        ? isEn
                          ? "Fetching…"
                          : "拉取中…"
                        : isEn
                        ? "Fetch Models"
                        : "拉取可用模型"}
                    </button>
                  </div>
                </div>

                {fetchedModels.length > 0 && (
                  <div style={{ display: "flex", gap: 8, alignItems: "center", paddingTop: 2 }}>
                    {fetchedModels.length > 12 && (
                      <input
                        className="settings-input"
                        style={{ width: 170 }}
                        placeholder={isEn ? "Filter models…" : "筛选模型名称…"}
                        value={modelFilter}
                        onChange={(e) => setModelFilter(e.target.value)}
                      />
                    )}
                    <select
                      className="settings-input"
                      style={{ flex: 1 }}
                      value={fetchedModels.includes(settings.llm.model) ? settings.llm.model : ""}
                      onChange={(e) => {
                        if (e.target.value) {
                          save({ llm: { ...settings.llm, model: e.target.value } });
                        }
                      }}
                    >
                      <option value="" disabled>
                        {isEn ? "— Select a fetched model —" : "— 从拉取的可用模型中选择 —"}
                      </option>
                      {fetchedModels
                        .filter((m) => !modelFilter.trim() || m.toLowerCase().includes(modelFilter.trim().toLowerCase()))
                        .map((m) => (
                          <option key={m} value={m}>
                            {m}
                          </option>
                        ))}
                    </select>
                  </div>
                )}

                {modelsError && (
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 6,
                      fontSize: 12,
                      color: "#f87171",
                      background: "rgba(239, 68, 68, 0.10)",
                      border: "1px solid rgba(239, 68, 68, 0.30)",
                      borderRadius: 8,
                      padding: "6px 10px",
                    }}
                  >
                    <AlertCircle size={14} style={{ flexShrink: 0 }} />
                    <span>{modelsError}</span>
                  </div>
                )}
              </div>

              <div className="settings-row">
                <span>{isEn ? "Default Target Language" : "默认目标语言"}</span>
                <select
                  className="settings-input"
                  value={settings.llm.targetLanguage}
                  onChange={(e) => save({ llm: { ...settings.llm, targetLanguage: e.target.value } })}
                >
                  <option value="zh-Hans">简体中文</option>
                  <option value="en">English</option>
                  <option value="ja">日本語</option>
                  <option value="ko">한국어</option>
                  <option value="zh-Hant">繁體中文</option>
                </select>
              </div>

              {/* Test Connection */}
              <div className="settings-row">
                <div style={{ fontSize: 12 }}>
                  {connResult ? (
                    <span style={{ color: connResult.ok ? "#4ade80" : "#f87171", fontWeight: 500 }}>
                      {connResult.message}
                    </span>
                  ) : (
                    <span style={{ color: "var(--text-muted)" }}>
                      {isEn
                        ? "Send a quick test translation (\"Hello\") to verify configuration"
                        : "发送一条测试翻译（\"Hello\"）验证当前接口、密钥和模型是否可用"}
                    </span>
                  )}
                </div>
                <button
                  type="button"
                  className="pill-btn primary"
                  data-testid="test-llm-btn"
                  disabled={testingConn}
                  onClick={async () => {
                    setTestingConn(true);
                    setConnResult(null);
                    try {
                      const typedKey = apiKeyInput.trim();
                      if (typedKey) {
                        await invoke("save_llm_api_key", {
                          presetId: settings.llm.presetId,
                          apiKey: typedKey,
                        });
                        setApiKeyInput("");
                      }
                      const res = await invoke<{ translation: string; durationMs: number }>(
                        "test_llm_connection",
                        { apiKeyOverride: typedKey || null }
                      );
                      setConnResult({
                        ok: true,
                        message: isEn
                          ? `Connected: "${res.translation}" (${res.durationMs} ms)`
                          : `连接成功：译文「${res.translation}」（${res.durationMs} ms）`,
                      });
                    } catch (err) {
                      setConnResult({ ok: false, message: String(err) });
                    } finally {
                      setTestingConn(false);
                    }
                  }}
                >
                  {testingConn ? <Loader2 size={13} className="spin" /> : <PlugZap size={13} />}
                  {testingConn ? (isEn ? "Testing…" : "测试中…") : isEn ? "Test Connection" : "测试连接"}
                </button>
              </div>
            </div>
          </>
        )}

        {tab === "security" && (
          <>
            <h2 style={{ marginTop: 0, fontSize: 18 }}>{isEn ? "Clipboard Security · Address Guard" : "剪贴板安全 · 地址守护"}</h2>
            <div className="settings-group">
              <div className="settings-row">
                <div>
                  <div style={{ fontWeight: 600 }}>{isEn ? "Enable Address Guard" : "开启地址守护"}</div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)", marginTop: 2 }}>
                    {isEn
                      ? "Alerts immediately if a copied crypto address or bank card is silently replaced by clipboard-hijacking malware."
                      : "当你复制的加密货币地址或银行卡号在短时间内被恶意程序偷换时，立即弹窗警示并禁止粘贴替换值。"}
                  </div>
                </div>
                <input
                  type="checkbox"
                  checked={settings.addressGuardEnabled}
                  onChange={(e) => save({ addressGuardEnabled: e.target.checked })}
                />
              </div>

              <div className="settings-row" style={{ flexDirection: "column", alignItems: "flex-start" }}>
                <div style={{ fontWeight: 600, marginBottom: 8 }}>{isEn ? "Protected Types" : "守护的内容类型"}</div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                  {ALL_KINDS.map((k) => {
                    const active = settings.guardedKinds.includes(k);
                    return (
                      <button
                        key={k}
                        className={`pill-btn ${active ? "primary" : "secondary"}`}
                        onClick={() => {
                          const next = active
                            ? settings.guardedKinds.filter((x) => x !== k)
                            : [...settings.guardedKinds, k];
                          save({ guardedKinds: next });
                        }}
                      >
                        {sensitiveKindLabel(k, settings.language)}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="settings-row">
                <span>{isEn ? "Test Tamper Alert Window" : "模拟地址被偷换警示（演练）"}</span>
                <button className="pill-btn secondary" onClick={() => invoke("simulate_tamper_test")}>
                  <TestTube2 size={13} /> {isEn ? "Simulate Tamper" : "触发模拟警示"}
                </button>
              </div>
            </div>

            <h3 style={{ fontSize: 14, marginBottom: 8 }}>{isEn ? "Security Log" : "安全事件记录"}</h3>
            <div className="settings-group">
              {secLog.length === 0 ? (
                <div style={{ padding: "14px 0", fontSize: 12.5, color: "var(--text-muted)" }}>
                  {isEn ? "No tamper events recorded." : "暂无地址替换警示记录，剪贴板一切安全。"}
                </div>
              ) : (
                secLog.slice(0, 20).map((entry) => (
                  <div key={entry.id} className="settings-row" style={{ fontSize: 12 }}>
                    <div>
                      <strong>{sensitiveKindLabel(entry.kind, settings.language)}</strong> ·{" "}
                      <span style={{ color: "var(--text-muted)" }}>
                        {new Date(entry.timestamp).toLocaleString()}
                      </span>
                      <div style={{ fontFamily: "var(--font-mono)", fontSize: 11, marginTop: 2 }}>
                        {entry.originalPreview} → <span style={{ color: "#f87171" }}>{entry.replacementPreview}</span>
                      </div>
                    </div>
                    <span className="keycap">{entry.resolution}</span>
                  </div>
                ))
              )}
            </div>
          </>
        )}

        {tab === "privacy" && (
          <>
            <h2 style={{ marginTop: 0, fontSize: 18 }}>{isEn ? "Privacy & Local Encryption" : "隐私与本地加密"}</h2>
            <div className="settings-group">
              <div className="settings-row">
                <div>
                  <div style={{ fontWeight: 600 }}>{isEn ? "Skip suspected secrets & API keys" : "自动跳过疑似密钥 / API Key / JWT / 私钥"}</div>
                  <div style={{ fontSize: 12, color: "var(--text-muted)", marginTop: 2 }}>
                    {isEn
                      ? "Automatically ignores PEM private keys, AWS/GitHub/OpenAI/Stripe/Slack keys, and JWT tokens."
                      : "同时遵守 Windows 剪贴板隐私标记（1Password / KeePass / Bitwarden 机密剪贴板不会记录）。"}
                  </div>
                </div>
                <input
                  type="checkbox"
                  checked={settings.ignoreSecrets}
                  onChange={(e) => save({ ignoreSecrets: e.target.checked })}
                />
              </div>

              <div className="settings-row" style={{ flexDirection: "column", alignItems: "flex-start" }}>
                <div style={{ fontWeight: 600, marginBottom: 6 }}>{isEn ? "Ignored Applications (.exe)" : "忽略的应用进程（不记录来自这些应用的复制）"}</div>
                <div style={{ display: "flex", gap: 6, width: "100%", marginBottom: 8 }}>
                  <input
                    className="settings-input"
                    style={{ flex: 1 }}
                    placeholder="e.g. keepassxc.exe"
                    value={newIgnoredApp}
                    onChange={(e) => setNewIgnoredApp(e.target.value)}
                  />
                  <button
                    className="pill-btn primary"
                    onClick={() => {
                      const val = newIgnoredApp.trim();
                      if (val && !settings.ignoredApps.includes(val)) {
                        save({ ignoredApps: [...settings.ignoredApps, val] });
                        setNewIgnoredApp("");
                      }
                    }}
                  >
                    {isEn ? "Add" : "添加"}
                  </button>
                </div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                  {settings.ignoredApps.map((app) => (
                    <span
                      key={app}
                      className="pill-btn secondary"
                      style={{ cursor: "pointer" }}
                      onClick={() =>
                        save({ ignoredApps: settings.ignoredApps.filter((a) => a !== app) })
                      }
                      title="Click to remove"
                    >
                      {app} ×
                    </span>
                  ))}
                </div>
              </div>
            </div>
          </>
        )}

        {tab === "about" && (
          <>
            <h2 style={{ marginTop: 0, fontSize: 18 }}>{isEn ? "About Cubby for Windows" : "关于 Cubby for Windows"}</h2>
            <div className="settings-group" style={{ padding: 20 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 14, marginBottom: 14 }}>
                <img src="/icon.png" alt="Cubby" width={56} height={56} style={{ borderRadius: 14 }} />
                <div>
                  <div style={{ fontSize: 18, fontWeight: 700 }}>Cubby · 小格子 (Windows Edition)</div>
                  <div style={{ fontSize: 12.5, color: "var(--text-secondary)" }}>
                    v0.3.1 · Rust + Win32 + AES-256-GCM + Windows DPAPI
                  </div>
                </div>
              </div>
              <p style={{ fontSize: 13, lineHeight: 1.7, color: "var(--text-secondary)", margin: 0 }}>
                {isEn
                  ? "Ported from github.com/no1coder/cubby to Windows. Local-only encrypted clipboard manager with Address Guard, Clothesline, Screenshot & Annotation, Text Pick, and OpenAI-compatible AI translation."
                  : "基于 github.com/no1coder/cubby 设计的 Windows 原生适配版本。数据全程加密保存于本机（AES-256-GCM + Windows DPAPI），支持秒搜秒贴、五种面板布局、拆词、晾衣绳、截图与标注、地址守护及兼容 OpenAI 接口的 AI 翻译。"}
              </p>
            </div>
          </>
        )}
      </div>
    </div>
  );
};

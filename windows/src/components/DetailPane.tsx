import React, { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  X,
  Copy,
  Check,
  ExternalLink,
  FolderOpen,
  Languages,
  Scissors,
  Eye,
  Pin,
  Shirt,
  Loader2,
  Settings,
  ScanText,
} from "lucide-react";
import { AppLanguage, ClipItemView, OcrResult, TextPickToken } from "../types";
import { t } from "../i18n";
import { SyntaxCode } from "./SyntaxCode";

export type DetailMode = "none" | "preview" | "textPick" | "translate";

interface DetailPaneProps {
  mode: DetailMode;
  item: ClipItemView | null;
  lang: AppLanguage;
  targetAppName?: string | null;
  defaultTargetLang: string;
  onClose: () => void;
  onSwitchMode: (mode: DetailMode) => void;
  onPasteItem: (plain: boolean, copyOnly: boolean) => void;
  onPasteCustomText: (text: string, copyOnly: boolean) => void;
  onSaveNewText: (text: string) => void;
  onPinToScreen: () => void;
  onToggleClothesline: () => void;
  onOpenSettings: (tab: string) => void;
}

const TARGET_LANGS = [
  { code: "zh-Hans", label: "简体中文" },
  { code: "en", label: "English" },
  { code: "ja", label: "日本語" },
  { code: "ko", label: "한국어" },
  { code: "zh-Hant", label: "繁體中文" },
  { code: "fr", label: "Français" },
  { code: "de", label: "Deutsch" },
  { code: "es", label: "Español" },
];

export const DetailPane: React.FC<DetailPaneProps> = ({
  mode,
  item,
  lang,
  targetAppName,
  defaultTargetLang,
  onClose,
  onSwitchMode,
  onPasteItem,
  onPasteCustomText,
  onSaveNewText,
  onPinToScreen,
  onToggleClothesline,
  onOpenSettings,
}) => {
  const dict = t(lang);
  const [tokens, setTokens] = useState<TextPickToken[]>([]);
  const [selectedIdx, setSelectedIdx] = useState<Set<number>>(new Set());
  const [draggingPick, setDraggingPick] = useState<boolean>(false);
  const [dragSelectValue, setDragSelectValue] = useState<boolean>(true);

  // Translation state
  const [transLang, setTransLang] = useState<string>(defaultTargetLang || "zh-Hans");
  const [transView, setTransView] = useState<"translated" | "bilingual" | "original">("translated");
  const [translatedText, setTranslatedText] = useState<string>("");
  const [translating, setTranslating] = useState<boolean>(false);
  const [transError, setTransError] = useState<string | null>(null);
  const [copiedFlag, setCopiedFlag] = useState<boolean>(false);
  const [ocrTextForImage, setOcrTextForImage] = useState<string>("");
  const [ocrLoading, setOcrLoading] = useState<boolean>(false);

  const isTampered = Boolean(item?.sensitive?.tampered);

  // Load TextPick tokens when item changes (supports both Text and Image via WinRT OCR!)
  useEffect(() => {
    setSelectedIdx(new Set());
    setOcrTextForImage("");
    if (mode === "textPick" && item?.text) {
      invoke<TextPickToken[]>("tokenize_text", { text: item.text })
        .then(setTokens)
        .catch(() => setTokens([]));
    } else if (mode === "textPick" && item?.kind === "image") {
      setOcrLoading(true);
      invoke<OcrResult>("ocr_clip_item", { id: item.id, preferLang: "auto" })
        .then(async (res) => {
          setOcrTextForImage(res.fullText);
          if (res.fullText.trim()) {
            const toks = await invoke<TextPickToken[]>("tokenize_text", { text: res.fullText });
            setTokens(toks);
          } else {
            setTokens([]);
          }
        })
        .catch(() => setTokens([]))
        .finally(() => setOcrLoading(false));
    } else {
      setTokens([]);
    }
  }, [mode, item?.id]);

  // Run / read cached translation when entering translate mode (supports BOTH Text and Image!)
  useEffect(() => {
    setTransError(null);
    if (mode !== "translate" || !item || (!item.text && item.kind !== "image")) {
      setTranslatedText("");
      return;
    }
    if (item.kind === "image") {
      invoke<OcrResult>("ocr_clip_item", {
        id: item.id,
        preferLang: transLang.startsWith("zh") ? "en-US" : "auto",
      })
        .then((res) => setOcrTextForImage(res.fullText))
        .catch(() => {});
    }
    const cached = item.translations?.[transLang];
    if (cached) {
      setTranslatedText(cached);
      setTranslating(false);
      return;
    }
    let cancelled = false;
    setTranslating(true);
    setTranslatedText("");
    invoke<string>("translate_item", { id: item.id, targetLang: transLang })
      .then((res) => {
        if (!cancelled) {
          setTranslatedText(res);
          setTranslating(false);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setTransError(String(err));
          setTranslating(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [mode, item?.id, transLang]);

  useEffect(() => {
    const stop = () => setDraggingPick(false);
    window.addEventListener("mouseup", stop);
    return () => window.removeEventListener("mouseup", stop);
  }, []);

  const sourceText = item?.text || ocrTextForImage;

  const pickedText = useMemo(() => {
    if (!sourceText || selectedIdx.size === 0) return "";
    const sorted = Array.from(selectedIdx).sort((a, b) => a - b);
    let result = "";
    for (let i = 0; i < sorted.length; i++) {
      const curr = tokens[sorted[i]];
      if (!curr) continue;
      if (i > 0) {
        const prev = tokens[sorted[i - 1]];
        if (prev && sorted[i] === sorted[i - 1] + 1) {
          // Consecutive tokens: preserve exact original text between them
          result += sourceText.slice(prev.end, curr.start);
        } else if (curr.lineBreaksBefore > 0) {
          result += "\n";
        } else {
          // Space between non-adjacent ASCII words
          const prevLast = result.slice(-1);
          const currFirst = curr.text.charAt(0);
          if (/[A-Za-z0-9]/.test(prevLast) && /[A-Za-z0-9]/.test(currFirst)) {
            result += " ";
          }
        }
      }
      result += curr.text;
    }
    return result;
  }, [sourceText, selectedIdx, tokens]);

  if (mode === "none" || !item) return null;

  const toggleToken = (idx: number, force?: boolean) => {
    setSelectedIdx((prev) => {
      const next = new Set(prev);
      const shouldAdd = force !== undefined ? force : !next.has(idx);
      if (shouldAdd) next.add(idx);
      else next.delete(idx);
      return next;
    });
  };

  const flashCopied = () => {
    setCopiedFlag(true);
    setTimeout(() => setCopiedFlag(false), 1400);
  };

  return (
    <div className="cubby-detail-panel">
      {/* Header */}
      <div
        style={{
          padding: "10px 14px",
          borderBottom: "1px solid var(--panel-border)",
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 8,
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
          <button
            className={`pill-btn ${mode === "preview" ? "primary" : "secondary"}`}
            onClick={() => onSwitchMode("preview")}
          >
            <Eye size={12} /> {dict.previewTitle}
          </button>
          <button
            className={`pill-btn ${mode === "textPick" ? "primary" : "secondary"}`}
            onClick={() => onSwitchMode("textPick")}
          >
            <Scissors size={12} /> {dict.textPickTitle}
          </button>
          <button
            className={`pill-btn ${mode === "translate" ? "primary" : "secondary"}`}
            onClick={() => onSwitchMode("translate")}
          >
            <Languages size={12} /> {dict.translateTitle}
          </button>
        </div>
        <button className="icon-btn" style={{ width: 28, height: 28 }} onClick={onClose}>
          <X size={15} />
        </button>
      </div>

      {/* Body */}
      <div className="thin-scrollbar" style={{ flex: 1, overflowY: "auto", padding: "14px 16px" }}>
        {mode === "preview" && (
          <>
            {item.kind === "image" && item.imageDataUrl && (
              <div style={{ textAlign: "center" }}>
                <img
                  src={item.imageDataUrl}
                  alt="Preview"
                  style={{ maxWidth: "100%", maxHeight: 420, borderRadius: 10, boxShadow: "0 4px 18px rgba(0,0,0,0.22)" }}
                />
                {item.image && (
                  <div style={{ marginTop: 10, fontSize: 12, color: "var(--text-secondary)" }}>
                    {item.image.width} × {item.image.height} px
                  </div>
                )}
              </div>
            )}

            {item.kind === "color" && item.colorInfo && (
              <div>
                <div
                  style={{
                    height: 150,
                    borderRadius: 14,
                    background: item.colorInfo.hex,
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    fontFamily: "var(--font-mono)",
                    fontSize: 24,
                    fontWeight: 700,
                    color: item.colorInfo.isDark ? "#fff" : "#111",
                    marginBottom: 14,
                  }}
                >
                  {item.colorInfo.hex}
                </div>
                <div style={{ fontSize: 13, lineHeight: 2 }}>
                  <div>HEX: <code>{item.colorInfo.hex}</code></div>
                  <div>RGB: <code>{item.colorInfo.rgbString}</code></div>
                  <div>Opacity: <code>{Math.round(item.colorInfo.a * 100)}%</code></div>
                </div>
              </div>
            )}

            {item.kind === "code" && (
              <pre
                style={{
                  margin: 0,
                  padding: 14,
                  borderRadius: 12,
                  background: "#1d1f2b",
                  color: "#e5e7eb",
                  fontFamily: "var(--font-mono)",
                  fontSize: 12,
                  lineHeight: 1.55,
                  whiteSpace: "pre-wrap",
                  wordBreak: "break-word",
                }}
              >
                <SyntaxCode code={item.text || ""} />
              </pre>
            )}

            {item.kind === "file" && (
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                {item.filePaths.map((fp, i) => {
                  const exists = item.filesExist[i] ?? true;
                  return (
                    <div
                      key={i}
                      style={{
                        padding: "9px 12px",
                        borderRadius: 9,
                        background: "var(--chip-bg)",
                        display: "flex",
                        alignItems: "center",
                        justifyContent: "space-between",
                        gap: 8,
                      }}
                    >
                      <div style={{ minWidth: 0 }}>
                        <div style={{ fontSize: 13, fontWeight: 600, textDecoration: exists ? "none" : "line-through" }}>
                          {fp.split(/[\\/]/).pop()}
                        </div>
                        <div style={{ fontSize: 11, color: "var(--text-muted)", wordBreak: "break-all" }}>{fp}</div>
                      </div>
                      {exists && (
                        <div style={{ display: "flex", gap: 4, flexShrink: 0 }}>
                          <button
                            className="pill-btn secondary"
                            onClick={() => invoke("open_item_target", { target: fp, reveal: false })}
                          >
                            <ExternalLink size={12} />
                          </button>
                          <button
                            className="pill-btn secondary"
                            onClick={() => invoke("open_item_target", { target: fp, reveal: true })}
                          >
                            <FolderOpen size={12} />
                          </button>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            )}

            {(item.kind === "text" || item.kind === "link") && (
              <div style={{ fontSize: 13.5, lineHeight: 1.65, whiteSpace: "pre-wrap", wordBreak: "break-word" }}>
                {item.linkTitle && (
                  <div style={{ fontSize: 15, fontWeight: 700, marginBottom: 8 }}>{item.linkTitle}</div>
                )}
                {item.text}
                {item.kind === "link" && item.text && (
                  <div style={{ marginTop: 14 }}>
                    <button
                      className="pill-btn secondary"
                      onClick={() => invoke("open_item_target", { target: item.text, reveal: false })}
                    >
                      <ExternalLink size={12} /> {dict.openTarget}
                    </button>
                  </div>
                )}
              </div>
            )}
          </>
        )}

        {mode === "textPick" && (
          <>
            {ocrLoading ? (
              <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "40px 20px", justifyContent: "center", color: "var(--text-secondary)" }}>
                <Loader2 size={16} className="spin" /> {lang === "en" ? "Recognizing text in image…" : "正在识别图中文字…"}
              </div>
            ) : !sourceText || tokens.length === 0 ? (
              <div style={{ textAlign: "center", padding: "60px 20px", color: "var(--text-muted)" }}>
                <Scissors size={32} style={{ marginBottom: 10, opacity: 0.6 }} />
                <div>{dict.textPickUnsupported}</div>
              </div>
            ) : (
              <div>
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    marginBottom: 12,
                    fontSize: 12,
                    color: "var(--text-secondary)",
                  }}
                >
                  <span>{dict.textPickSubtitle(tokens.length)}</span>
                  <button
                    className="pill-btn secondary"
                    onClick={() => {
                      if (selectedIdx.size === tokens.length) setSelectedIdx(new Set());
                      else setSelectedIdx(new Set(tokens.map((tk) => tk.index)));
                    }}
                  >
                    {selectedIdx.size === tokens.length ? dict.textPickClear : dict.textPickSelectAll}
                  </button>
                </div>

                <div style={{ lineHeight: 1.4 }}>
                  {tokens.map((tk) => {
                    const isSel = selectedIdx.has(tk.index);
                    return (
                      <React.Fragment key={tk.index}>
                        {tk.lineBreaksBefore > 0 && (
                          <div style={{ height: tk.lineBreaksBefore > 1 ? 10 : 2 }} />
                        )}
                        <span
                          className={`tp-token ${tk.kind} ${isSel ? "selected" : ""}`}
                          onMouseDown={(e) => {
                            e.preventDefault();
                            const nextVal = !isSel;
                            setDraggingPick(true);
                            setDragSelectValue(nextVal);
                            toggleToken(tk.index, nextVal);
                          }}
                          onMouseEnter={() => {
                            if (draggingPick) toggleToken(tk.index, dragSelectValue);
                          }}
                        >
                          {tk.text}
                        </span>
                      </React.Fragment>
                    );
                  })}
                </div>

                {pickedText && (
                  <div
                    style={{
                      marginTop: 14,
                      padding: "8px 10px",
                      borderRadius: 8,
                      background: "var(--field-bg)",
                      fontSize: 12,
                      color: "var(--text-primary)",
                      wordBreak: "break-word",
                    }}
                  >
                    「{pickedText.slice(0, 200)}
                    {pickedText.length > 200 ? "…" : ""}」
                  </div>
                )}
              </div>
            )}
          </>
        )}

        {mode === "translate" && (
          <>
            {!item.text && item.kind !== "image" ? (
              <div style={{ textAlign: "center", padding: "60px 20px", color: "var(--text-muted)" }}>
                <Languages size={32} style={{ marginBottom: 10, opacity: 0.6 }} />
                <div>{dict.translateUnsupported}</div>
              </div>
            ) : (
              <div>
                <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8, marginBottom: 12 }}>
                  <select
                    className="settings-input"
                    value={transLang}
                    onChange={(e) => setTransLang(e.target.value)}
                  >
                    {TARGET_LANGS.map((l) => (
                      <option key={l.code} value={l.code}>
                        {l.label}
                      </option>
                    ))}
                  </select>
                  <div style={{ display: "flex", gap: 4 }}>
                    {(["translated", "bilingual", "original"] as const).map((tab) => (
                      <button
                        key={tab}
                        className={`pill-btn ${transView === tab ? "primary" : "secondary"}`}
                        style={{ padding: "3px 8px", fontSize: 11 }}
                        onClick={() => setTransView(tab)}
                      >
                        {tab === "translated"
                          ? dict.translateTabTranslated
                          : tab === "bilingual"
                          ? dict.translateTabBilingual
                          : dict.translateTabOriginal}
                      </button>
                    ))}
                  </div>
                </div>

                {translating && (
                  <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "28px 0", color: "var(--text-secondary)", fontSize: 13 }}>
                    <Loader2 size={16} className="spin" /> {item.kind === "image" ? (lang === "en" ? "Recognizing & translating image text…" : "正在识别图中文字并翻译…") : dict.translateTranslating}
                  </div>
                )}

                {transError && (
                  <div
                    style={{
                      padding: 14,
                      borderRadius: 12,
                      background: "rgba(245,158,11,0.12)",
                      border: "1px solid rgba(245,158,11,0.35)",
                      fontSize: 12.5,
                    }}
                  >
                    <div style={{ marginBottom: 10, lineHeight: 1.5 }}>{transError}</div>
                    <button className="pill-btn primary" onClick={() => onOpenSettings("translation")}>
                      <Settings size={12} /> {dict.translateGoSettings}
                    </button>
                  </div>
                )}

                {!translating && !transError && (
                  <div style={{ fontSize: 13.5, lineHeight: 1.65, whiteSpace: "pre-wrap", wordBreak: "break-word" }}>
                    {transView === "translated" && translatedText}
                    {transView === "original" && (item.text || ocrTextForImage)}
                    {transView === "bilingual" && (
                      <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
                        <div style={{ padding: 10, borderRadius: 10, background: "var(--field-bg)", color: "var(--text-secondary)" }}>
                          {item.text || ocrTextForImage}
                        </div>
                        <div style={{ padding: 10, borderRadius: 10, background: "var(--accent-soft)" }}>
                          {translatedText}
                        </div>
                      </div>
                    )}
                  </div>
                )}
              </div>
            )}
          </>
        )}
      </div>

      {/* Footer Actions */}
      <div className="panel-footer">
        {mode === "preview" && (
          <>
            <span>
              {item.text
                ? `${item.text.length} chars · ${item.text.split("\n").length} lines`
                : item.image
                ? `${item.image.width}×${item.image.height}`
                : `${item.filePaths.length} files`}
            </span>
            <div style={{ display: "flex", gap: 6 }}>
              {item.kind === "image" && (
                <>
                  <button
                    className="pill-btn secondary"
                    title={lang === "en" ? "Translate text in image" : "识别并翻译图中文字"}
                    onClick={() => onSwitchMode("translate")}
                  >
                    <Languages size={12} /> {dict.translate}
                  </button>
                  <button
                    className="pill-btn secondary"
                    title={lang === "en" ? "Extract & pick words" : "提取图中文字"}
                    onClick={() => onSwitchMode("textPick")}
                  >
                    <ScanText size={12} />
                  </button>
                  <button className="pill-btn secondary" onClick={onPinToScreen}>
                    <Pin size={12} /> {dict.pinToScreen}
                  </button>
                  <button className="pill-btn secondary" onClick={onToggleClothesline}>
                    <Shirt size={12} />
                  </button>
                </>
              )}
              {!isTampered && item.text && (
                <button className="pill-btn secondary" onClick={() => onPasteItem(true, false)}>
                  {dict.pastePlain}
                </button>
              )}
              {!isTampered && (
                <button className="pill-btn primary" onClick={() => onPasteItem(false, false)}>
                  {targetAppName ? dict.pasteTo(targetAppName) : dict.paste}
                </button>
              )}
            </div>
          </>
        )}

        {mode === "textPick" && (
          <>
            <span>{dict.textPickSelected(selectedIdx.size, pickedText.length)}</span>
            <div style={{ display: "flex", gap: 6 }}>
              <button
                className="pill-btn secondary"
                disabled={!pickedText || isTampered}
                onClick={() => {
                  onPasteCustomText(pickedText, true);
                  flashCopied();
                }}
              >
                {copiedFlag ? <Check size={12} /> : <Copy size={12} />} {dict.copyOnly}
              </button>
              <button
                className="pill-btn primary"
                disabled={!pickedText || isTampered}
                onClick={() => onPasteCustomText(pickedText, false)}
              >
                {targetAppName ? dict.pasteTo(targetAppName) : dict.paste}
              </button>
            </div>
          </>
        )}

        {mode === "translate" && (
          <>
            <span>{translatedText ? `${translatedText.length} chars` : ""}</span>
            <div style={{ display: "flex", gap: 6 }}>
              <button
                className="pill-btn secondary"
                disabled={!translatedText || isTampered}
                onClick={() => {
                  onPasteCustomText(translatedText, true);
                  flashCopied();
                }}
              >
                {copiedFlag ? <Check size={12} /> : <Copy size={12} />} {dict.translateCopy}
              </button>
              <button
                className="pill-btn secondary"
                disabled={!translatedText}
                onClick={() => onSaveNewText(translatedText)}
              >
                {dict.translateSaveNew}
              </button>
              <button
                className="pill-btn primary"
                disabled={!translatedText || isTampered}
                onClick={() => onPasteCustomText(translatedText, false)}
              >
                {dict.translatePaste}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
};

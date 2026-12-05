import React, { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Search,
  PanelRight,
  PanelBottom,
  LayoutTemplate,
  Camera,
  Settings,
  Star,
  Keyboard,
  X,
  AlertTriangle,
  PauseCircle,
  Clipboard,
  Shirt,
  Pin,
  Trash2,
} from "lucide-react";
import { CategoryFilter, ClipItemView, PanelStatePayload } from "../types";
import { dayGroupKey, formatRelativeTime, t } from "../i18n";
import { CardItem } from "../components/CardItem";
import { DetailMode, DetailPane } from "../components/DetailPane";

const CATEGORIES: CategoryFilter[] = ["all", "text", "link", "code", "image", "file", "color", "favorites"];

function matchesQuery(item: ClipItemView, terms: string[]): boolean {
  if (terms.length === 0) return true;
  const hay = [
    item.text || "",
    item.linkTitle || "",
    item.linkDomain || "",
    item.codeLanguage || "",
    item.colorInfo?.hex || "",
    item.source?.displayName || "",
    item.source?.processName || "",
    item.filePaths.join(" "),
    ...Object.values(item.translations || {}),
  ]
    .join(" ")
    .toLowerCase();
  return terms.every((term) => hay.includes(term));
}

export const MainPanel: React.FC = () => {
  const [state, setState] = useState<PanelStatePayload | null>(null);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<CategoryFilter>("all");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [detailMode, setDetailMode] = useState<DetailMode>("none");
  const [showHelp, setShowHelp] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);

  const showToast = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 2200);
  };

  const refresh = () => {
    invoke<PanelStatePayload>("get_panel_state").then(setState).catch(console.error);
  };

  useEffect(() => {
    refresh();
    const un1 = listen<PanelStatePayload>("cubby://state-updated", (e) => {
      setState(e.payload);
    });
    const un2 = listen<{ imagesOnly: boolean }>("cubby://panel-opened", (e) => {
      setQuery("");
      setShowHelp(false);
      if (e.payload.imagesOnly) {
        setCategory("image");
      }
      setSelectedIndex(0);
      setTimeout(() => searchRef.current?.focus(), 30);
    });
    return () => {
      un1.then((f) => f());
      un2.then((f) => f());
    };
  }, []);

  // Apply theme
  useEffect(() => {
    if (!state) return;
    const pref = state.settings.appearance;
    const isDark =
      pref === "dark" ||
      (pref === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
    document.documentElement.setAttribute("data-theme", isDark ? "dark" : "light");
  }, [state?.settings.appearance]);

  // Expand window when detail pane opens/closes
  useEffect(() => {
    invoke("set_panel_detail_expanded", { expanded: detailMode !== "none" }).catch(() => {});
  }, [detailMode]);

  const lang = state?.settings.language || "zh-hans";
  const dict = t(lang);
  const isShelf = state?.settings.panelPosition === "dockBottom";

  const searchTerms = useMemo(
    () =>
      query
        .trim()
        .toLowerCase()
        .split(/\s+/)
        .filter(Boolean),
    [query]
  );

  const queryMatchedItems = useMemo(() => {
    if (!state) return [];
    return state.items.filter((it) => matchesQuery(it, searchTerms));
  }, [state?.items, searchTerms]);

  const categoryCounts = useMemo(() => {
    const counts: Record<CategoryFilter, number> = {
      all: queryMatchedItems.length,
      text: 0,
      link: 0,
      code: 0,
      image: 0,
      file: 0,
      color: 0,
      favorites: 0,
    };
    for (const it of queryMatchedItems) {
      counts[it.kind] = (counts[it.kind] || 0) + 1;
      if (it.isFavorite) counts.favorites += 1;
    }
    return counts;
  }, [queryMatchedItems]);

  const filteredItems = useMemo(() => {
    if (category === "all") return queryMatchedItems;
    if (category === "favorites") return queryMatchedItems.filter((it) => it.isFavorite);
    return queryMatchedItems.filter((it) => it.kind === category);
  }, [queryMatchedItems, category]);

  // Assign Ctrl+1..9 numbers skipping tampered items (matching Cubby spec!)
  const shortcutMap = useMemo(() => {
    const map = new Map<string, number>();
    let num = 1;
    for (const it of filteredItems) {
      if (num > 9) break;
      if (it.sensitive?.tampered) continue;
      map.set(it.id, num++);
    }
    return map;
  }, [filteredItems]);

  useEffect(() => {
    if (selectedIndex >= filteredItems.length) {
      setSelectedIndex(Math.max(0, filteredItems.length - 1));
    }
  }, [filteredItems.length, selectedIndex]);

  const selectedItem = filteredItems[selectedIndex] || null;

  const doPaste = async (item: ClipItemView | null, plainText = false, copyOnly = false) => {
    if (!item) return;
    if (item.sensitive?.tampered) {
      showToast(dict.tamperedBlockedToast);
      return;
    }
    const usePlain = state?.settings.defaultPastePlain ? !plainText : plainText;
    try {
      await invoke("paste_item", {
        id: item.id,
        plainText: usePlain,
        copyOnly,
      });
      if (copyOnly) {
        showToast(dict.copiedToast);
      }
    } catch (e) {
      if (String(e).includes("TAMPERED_BLOCKED")) {
        showToast(dict.tamperedBlockedToast);
      }
    }
  };

  // Global Keyboard-First Navigation
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const ctrl = e.ctrlKey || e.metaKey;

      if (e.key === "Escape") {
        e.preventDefault();
        if (showHelp) {
          setShowHelp(false);
        } else if (detailMode !== "none") {
          setDetailMode("none");
        } else if (query.length > 0) {
          setQuery("");
        } else {
          invoke("hide_panel");
        }
        return;
      }

      if (showHelp) return;

      if (e.key === "Tab") {
        e.preventDefault();
        const idx = CATEGORIES.indexOf(category);
        const next = e.shiftKey
          ? (idx - 1 + CATEGORIES.length) % CATEGORIES.length
          : (idx + 1) % CATEGORIES.length;
        setCategory(CATEGORIES[next]);
        setSelectedIndex(0);
        return;
      }

      if (e.key === "ArrowDown" || (isShelf && e.key === "ArrowRight")) {
        e.preventDefault();
        setSelectedIndex((i) => Math.min(filteredItems.length - 1, i + 1));
        return;
      }
      if (e.key === "ArrowUp" || (isShelf && e.key === "ArrowLeft")) {
        e.preventDefault();
        setSelectedIndex((i) => Math.max(0, i - 1));
        return;
      }
      if (e.key === "Home") {
        e.preventDefault();
        setSelectedIndex(0);
        return;
      }
      if (e.key === "End") {
        e.preventDefault();
        setSelectedIndex(Math.max(0, filteredItems.length - 1));
        return;
      }
      if (e.key === "PageDown") {
        e.preventDefault();
        setSelectedIndex((i) => Math.min(filteredItems.length - 1, i + 5));
        return;
      }
      if (e.key === "PageUp") {
        e.preventDefault();
        setSelectedIndex((i) => Math.max(0, i - 5));
        return;
      }

      if (e.key === "Enter") {
        e.preventDefault();
        doPaste(selectedItem, e.shiftKey, ctrl);
        return;
      }

      // Space toggles preview when search box is empty
      if (e.key === " " && query === "" && document.activeElement !== null) {
        e.preventDefault();
        setDetailMode((m) => (m === "preview" ? "none" : "preview"));
        return;
      }

      if (ctrl && e.key >= "1" && e.key <= "9") {
        e.preventDefault();
        const targetNum = parseInt(e.key, 10);
        for (const [id, num] of shortcutMap.entries()) {
          if (num === targetNum) {
            const target = filteredItems.find((it) => it.id === id) || null;
            doPaste(target, false, false);
            break;
          }
        }
        return;
      }

      if (ctrl && e.key.toLowerCase() === "y") {
        e.preventDefault();
        setDetailMode((m) => (m === "preview" ? "none" : "preview"));
        return;
      }
      if (ctrl && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setDetailMode((m) => (m === "textPick" ? "none" : "textPick"));
        return;
      }
      if (ctrl && e.key.toLowerCase() === "t") {
        e.preventDefault();
        setDetailMode((m) => (m === "translate" ? "none" : "translate"));
        return;
      }
      if (ctrl && e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        if (selectedItem?.kind === "image") {
          invoke("pin_item_to_screen", { id: selectedItem.id });
        }
        return;
      }
      if (ctrl && e.key.toLowerCase() === "p") {
        e.preventDefault();
        if (selectedItem) invoke("toggle_favorite", { id: selectedItem.id });
        return;
      }
      if (ctrl && e.key.toLowerCase() === "l") {
        e.preventDefault();
        if (selectedItem?.kind === "image") {
          invoke("toggle_clothesline_item", { id: selectedItem.id });
        }
        return;
      }
      if (ctrl && e.key.toLowerCase() === "o") {
        e.preventDefault();
        if (selectedItem?.kind === "link" && selectedItem.text) {
          invoke("open_item_target", { target: selectedItem.text, reveal: false });
        } else if (selectedItem?.kind === "file" && selectedItem.filePaths[0]) {
          invoke("open_item_target", { target: selectedItem.filePaths[0], reveal: false });
        }
        return;
      }
      if (ctrl && (e.key === "Backspace" || e.key === "Delete")) {
        e.preventDefault();
        if (selectedItem) invoke("delete_item", { id: selectedItem.id });
        return;
      }
      if (ctrl && e.key.toLowerCase() === "z" && query === "") {
        e.preventDefault();
        invoke("undo_delete");
        return;
      }
      if (ctrl && e.key === ",") {
        e.preventDefault();
        invoke("open_settings", { tab: null });
        return;
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [filteredItems, selectedIndex, selectedItem, detailMode, showHelp, query, category, isShelf, shortcutMap, state]);

  const catLabel = (c: CategoryFilter) => {
    switch (c) {
      case "all":
        return dict.all;
      case "text":
        return dict.text;
      case "link":
        return dict.link;
      case "code":
        return dict.code;
      case "image":
        return dict.image;
      case "file":
        return dict.file;
      case "color":
        return dict.color;
      case "favorites":
        return "★";
    }
  };

  // Group items by Today / Yesterday / Earlier when not searching
  const groupedSections = useMemo(() => {
    if (searchTerms.length > 0 || isShelf || category === "image") {
      return [{ label: null as string | null, items: filteredItems }];
    }
    const buckets: Record<"today" | "yesterday" | "earlier", ClipItemView[]> = {
      today: [],
      yesterday: [],
      earlier: [],
    };
    for (const it of filteredItems) {
      buckets[dayGroupKey(it.createdAt)].push(it);
    }
    const out: { label: string | null; items: ClipItemView[] }[] = [];
    if (buckets.today.length) out.push({ label: dict.today, items: buckets.today });
    if (buckets.yesterday.length) out.push({ label: dict.yesterday, items: buckets.yesterday });
    if (buckets.earlier.length) out.push({ label: dict.earlier, items: buckets.earlier });
    return out;
  }, [filteredItems, searchTerms.length, isShelf, category, dict]);

  const posIcon =
    state?.settings.panelPosition === "dockRight" ? (
      <PanelRight size={16} />
    ) : state?.settings.panelPosition === "dockBottom" ? (
      <PanelBottom size={16} />
    ) : (
      <LayoutTemplate size={16} />
    );

  const isDocked =
    state?.settings.panelPosition === "dockRight" || state?.settings.panelPosition === "dockBottom";

  const flatIndexMap = useMemo(() => {
    const m = new Map<string, number>();
    filteredItems.forEach((it, idx) => m.set(it.id, idx));
    return m;
  }, [filteredItems]);

  return (
    <div
      className={`cubby-shell ${detailMode !== "none" ? "has-detail" : ""} ${
        isShelf ? "dock-bottom" : ""
      }`}
    >
      <div className="cubby-panel">
        {/* Top Search & Action Bar */}
        <div
          className="top-bar"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget && e.button === 0) {
              getCurrentWindow().startDragging().catch(() => {});
            }
          }}
        >
          <div className="search-box">
            <Search size={15} style={{ color: "var(--text-muted)", flexShrink: 0 }} />
            <input
              ref={searchRef}
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setSelectedIndex(0);
              }}
              placeholder={category === "image" ? dict.searchImagesPlaceholder : dict.searchPlaceholder}
              autoFocus
            />
            {query && (
              <button
                type="button"
                className="icon-btn"
                style={{ width: 20, height: 20 }}
                onClick={() => setQuery("")}
              >
                <X size={13} />
              </button>
            )}
          </div>

          <button
            type="button"
            className={`icon-btn ${isDocked ? "active" : ""}`}
            title={dict.layoutTooltip}
            onClick={() => invoke("cycle_panel_position").catch((err) => showToast(String(err)))}
          >
            {posIcon}
          </button>

          {state?.settings.clotheslineEnabled && (
            <button
              type="button"
              className="icon-btn"
              title={dict.clotheslineTooltip}
              onClick={() => invoke("show_clothesline").catch((err) => showToast(String(err)))}
              style={{ position: "relative" }}
            >
              <Shirt size={16} />
              {(state.settings.clotheslineIds.length || 0) > 0 && (
                <span
                  style={{
                    position: "absolute",
                    top: 3,
                    right: 3,
                    minWidth: 14,
                    height: 14,
                    borderRadius: 999,
                    background: "var(--accent)",
                    color: "#fff",
                    fontSize: 9,
                    fontWeight: 700,
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "center",
                    padding: "0 3px",
                  }}
                >
                  {state.settings.clotheslineIds.length}
                </span>
              )}
            </button>
          )}

          <button
            type="button"
            className="icon-btn"
            title={dict.screenshotTooltip}
            onClick={() => invoke("start_screenshot").catch((err) => showToast(String(err)))}
          >
            <Camera size={16} />
          </button>

          <button
            type="button"
            className="icon-btn"
            title={dict.settingsTooltip}
            onClick={() => invoke("open_settings", { tab: null }).catch((err) => showToast(String(err)))}
          >
            <Settings size={16} />
          </button>
        </div>

        {/* Category Segmented Bar */}
        <div className="category-bar no-scrollbar">
          {CATEGORIES.map((c) => {
            const count = categoryCounts[c];
            if (searchTerms.length > 0 && count === 0 && c !== category && c !== "all") {
              return null;
            }
            return (
              <button
                key={c}
                className={`cat-tab ${category === c ? "active" : ""}`}
                onClick={() => {
                  setCategory(c);
                  setSelectedIndex(0);
                }}
              >
                {c === "favorites" ? (
                  <Star size={12} fill={category === "favorites" ? "#f59e0b" : "none"} />
                ) : (
                  catLabel(c)
                )}
                {searchTerms.length > 0 && <span style={{ opacity: 0.7, fontSize: 10.5 }}>{count}</span>}
              </button>
            );
          })}
        </div>

        {/* Warning Banners */}
        {state?.activeTamper && (
          <div className="warning-banner danger">
            <span style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600 }}>
              <AlertTriangle size={14} color="#ef4444" /> {dict.tamperBanner}
            </span>
            <button className="pill-btn danger" onClick={() => invoke("open_tamper_alert")}>
              {dict.viewDetails}
            </button>
          </div>
        )}

        {state?.settings.recordingPaused && (
          <div className="warning-banner">
            <span style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <PauseCircle size={14} color="#f59e0b" /> {dict.recordingPaused}
            </span>
            <button
              className="pill-btn primary"
              onClick={() => {
                if (!state) return;
                invoke("update_settings", {
                  newSettings: { ...state.settings, recordingPaused: false },
                });
              }}
            >
              {dict.resume}
            </button>
          </div>
        )}

        {/* First-launch welcome bar */}
        {state && !state.settings.hasCompletedOnboarding && (
          <div
            style={{
              margin: "0 12px 6px",
              padding: "9px 12px",
              borderRadius: 12,
              background: "var(--accent-soft)",
              border: "1px solid rgba(59,130,246,0.3)",
              fontSize: 12,
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 8,
            }}
          >
            <div>
              <strong>Cubby for Windows</strong> · 按 <kbd>Ctrl+Shift+V</kbd> 随时呼出，历史加密保存于本机。
            </div>
            <button
              className="pill-btn primary"
              style={{ flexShrink: 0 }}
              onClick={() =>
                invoke("update_settings", {
                  newSettings: { ...state.settings, hasCompletedOnboarding: true },
                })
              }
            >
              知道了
            </button>
          </div>
        )}

        {/* Cards Area */}
        <div className={`cards-scroll no-scrollbar ${isShelf ? "shelf-mode" : ""}`}>
          {filteredItems.length === 0 ? (
            <div style={{ textAlign: "center", padding: isShelf ? "40px 20px" : "80px 24px", margin: "0 auto" }}>
              <div
                style={{
                  width: 54,
                  height: 54,
                  borderRadius: 15,
                  background: "var(--chip-bg)",
                  display: "inline-flex",
                  alignItems: "center",
                  justifyContent: "center",
                  marginBottom: 12,
                  color: "var(--text-muted)",
                }}
              >
                <Clipboard size={24} />
              </div>
              <div style={{ fontSize: 14, fontWeight: 600, marginBottom: 6 }}>
                {searchTerms.length > 0 ? dict.noResultsTitle : dict.emptyTitle}
              </div>
              <div style={{ fontSize: 12, color: "var(--text-muted)", lineHeight: 1.5, marginBottom: 12 }}>
                {searchTerms.length > 0 ? dict.noResultsDesc : dict.emptyDesc}
              </div>
              {searchTerms.length > 1 && (
                <button className="pill-btn secondary" onClick={() => setQuery(searchTerms[0])}>
                  {dict.searchFirstWord(searchTerms[0])}
                </button>
              )}
            </div>
          ) : category === "image" && !isShelf ? (
            <div className="cards-grid">
              {filteredItems.map((it, idx) => (
                <div
                  key={it.id}
                  className={`grid-tile ${idx === selectedIndex ? "selected" : ""}`}
                  onClick={() => setSelectedIndex(idx)}
                  onDoubleClick={() => doPaste(it)}
                >
                  <div className="hover-actions" onClick={(e) => e.stopPropagation()}>
                    {state?.settings.clotheslineEnabled && (
                      <button
                        className="hover-act-btn"
                        title={it.isOnClothesline ? dict.removeClothesline : dict.hangClothesline}
                        onClick={() => invoke("toggle_clothesline_item", { id: it.id })}
                      >
                        <Shirt size={13} color={it.isOnClothesline ? "#3b82f6" : "currentColor"} />
                      </button>
                    )}
                    <button
                      className="hover-act-btn"
                      title={dict.pinToScreen}
                      onClick={() => invoke("pin_item_to_screen", { id: it.id })}
                    >
                      <Pin size={13} />
                    </button>
                    <button
                      className="hover-act-btn danger"
                      title={dict.delete}
                      onClick={() => invoke("delete_item", { id: it.id })}
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                  {it.imageDataUrl && <img src={it.imageDataUrl} alt="Clip" />}
                  <div className="grid-tile-overlay">
                    <span>
                      {it.source?.displayName || "Image"} · {formatRelativeTime(it.createdAt, lang)}
                    </span>
                    {shortcutMap.get(it.id) && (
                      <span className="keycap" style={{ color: "#fff", borderColor: "rgba(255,255,255,0.3)" }}>
                        ^{shortcutMap.get(it.id)}
                      </span>
                    )}
                  </div>
                </div>
              ))}
            </div>
          ) : (
            groupedSections.map((sec, sIdx) => (
              <React.Fragment key={sIdx}>
                {sec.label && <div className="day-header">{sec.label}</div>}
                {sec.items.map((it) => {
                  const idx = flatIndexMap.get(it.id) ?? 0;
                  return (
                    <CardItem
                      key={it.id}
                      item={it}
                      selected={idx === selectedIndex}
                      shortcutNumber={shortcutMap.get(it.id)}
                      searchTerms={searchTerms}
                      lang={lang}
                      shelfMode={isShelf}
                      clotheslineEnabled={Boolean(state?.settings.clotheslineEnabled)}
                      onSelect={() => setSelectedIndex(idx)}
                      onPaste={() => doPaste(it)}
                      onFavorite={() => invoke("toggle_favorite", { id: it.id })}
                      onPreview={() => {
                        setSelectedIndex(idx);
                        setDetailMode((m) => (m === "preview" && selectedIndex === idx ? "none" : "preview"));
                      }}
                      onDelete={() => invoke("delete_item", { id: it.id })}
                      onPinToScreen={() => invoke("pin_item_to_screen", { id: it.id })}
                      onToggleClothesline={() => invoke("toggle_clothesline_item", { id: it.id })}
                      onOpenTamper={() => invoke("open_tamper_alert")}
                    />
                  );
                })}
              </React.Fragment>
            ))
          )}
        </div>

        {/* Bottom Status Footer */}
        <div className="panel-footer">
          <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
            {toast ? (
              <span style={{ color: "var(--accent)", fontWeight: 600 }}>{toast}</span>
            ) : state?.canUndoDelete ? (
              <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                <span>{dict.deletedUndo}</span>
                <button
                  className="pill-btn secondary"
                  style={{ padding: "2px 7px", fontSize: 10.5 }}
                  onClick={() => invoke("undo_delete")}
                >
                  {dict.undo} (Ctrl+Z)
                </button>
              </span>
            ) : (
              <span>
                {category === "image"
                  ? dict.imagesCount(filteredItems.length)
                  : dict.itemsCount(filteredItems.length)}
              </span>
            )}
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: 8, flexShrink: 0 }}>
            {selectedItem && !selectedItem.sensitive?.tampered && (
              <span style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>
                <span className="keycap">↵</span>
                <span>
                  {state?.targetAppName ? dict.pasteTo(state.targetAppName) : dict.paste}
                </span>
              </span>
            )}
            <button
              className="icon-btn"
              style={{ width: 24, height: 24 }}
              title={dict.helpTitle}
              onClick={() => setShowHelp((v) => !v)}
            >
              <Keyboard size={14} />
            </button>
          </div>
        </div>

        {/* Keyboard Shortcuts Help Overlay */}
        {showHelp && (
          <div className="help-overlay">
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 10 }}>
              <strong style={{ fontSize: 14 }}>{dict.helpTitle}</strong>
              <button className="icon-btn" style={{ width: 26, height: 26 }} onClick={() => setShowHelp(false)}>
                <X size={15} />
              </button>
            </div>
            <div className="thin-scrollbar" style={{ flex: 1, overflowY: "auto", paddingRight: 4 }}>
              {[
                ["打开 / 关闭面板", state?.settings.hotkeys.panel || "Ctrl+Shift+V"],
                ["只看图片网格", state?.settings.hotkeys.imageGrid || "Ctrl+Alt+V"],
                ["截图与标注", state?.settings.hotkeys.screenshot || "Alt+Shift+2"],
                ["显示 / 收起晾衣绳", state?.settings.hotkeys.clothesline || "Ctrl+Alt+T"],
                ["粘贴到上一应用", "Enter / 双击"],
                ["纯文本 / 切换格式粘贴", "Shift+Enter"],
                ["仅复制不粘贴", "Ctrl+Enter"],
                ["快速粘贴前九条", "Ctrl+1 – Ctrl+9"],
                ["侧边预览", "Space / Ctrl+Y"],
                ["拆词选取", "Ctrl+B"],
                ["AI 翻译卡", "Ctrl+T"],
                ["切换分类", "Tab / Shift+Tab"],
                ["收藏 / 取消收藏", "Ctrl+P"],
                ["挂到晾衣绳（图片）", "Ctrl+L"],
                ["贴到屏幕（图片）", "Ctrl+Shift+P"],
                ["删除 / 撤销删除", "Ctrl+Backspace / Ctrl+Z"],
                ["打开链接或文件", "Ctrl+O"],
                ["打开设置", "Ctrl+,"],
              ].map(([label, keys], i) => (
                <div key={i} className="shortcut-row">
                  <span>{label}</span>
                  <span className="keycap">{keys}</span>
                </div>
              ))}
            </div>
            <div style={{ marginTop: 10, textAlign: "right", fontSize: 11, color: "var(--text-muted)" }}>
              {dict.helpClose}
            </div>
          </div>
        )}
      </div>

      {/* Unified Side / Top Detail Panel (Preview / TextPick / Translate) */}
      <DetailPane
        mode={detailMode}
        item={selectedItem}
        lang={lang}
        targetAppName={state?.targetAppName}
        defaultTargetLang={state?.settings.llm.targetLanguage || "zh-Hans"}
        onClose={() => setDetailMode("none")}
        onSwitchMode={(m) => setDetailMode(m)}
        onPasteItem={(plain, copyOnly) => doPaste(selectedItem, plain, copyOnly)}
        onPasteCustomText={(text, copyOnly) => {
          invoke("paste_custom_text", { text, copyOnly });
          if (copyOnly) showToast(dict.copiedToast);
        }}
        onSaveNewText={(text) => {
          invoke("save_text_as_new_item", { text });
          showToast(dict.savedNewToast);
        }}
        onPinToScreen={() => selectedItem && invoke("pin_item_to_screen", { id: selectedItem.id })}
        onToggleClothesline={() =>
          selectedItem && invoke("toggle_clothesline_item", { id: selectedItem.id })
        }
        onOpenSettings={(tab) => invoke("open_settings", { tab })}
      />
    </div>
  );
};

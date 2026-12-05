import React from "react";
import {
  Star,
  Eye,
  Trash2,
  Pin,
  FileText,
  Folder,
  AlertTriangle,
  ShieldCheck,
  Sparkles,
  Shirt,
} from "lucide-react";
import { AppLanguage, ClipItemView, SensitiveKind } from "../types";
import { formatRelativeTime, groupAddressBy4, sensitiveKindLabel, t } from "../i18n";
import { SyntaxCode } from "./SyntaxCode";

function hashColor(str: string): string {
  const palette = ["#3b82f6", "#8b5cf6", "#ec4899", "#f59e0b", "#10b981", "#06b6d4", "#ef4444", "#6366f1"];
  let h = 0;
  for (let i = 0; i < str.length; i++) {
    h = (h * 31 + str.charCodeAt(i)) | 0;
  }
  return palette[Math.abs(h) % palette.length];
}

function chainBadgeMeta(kind: SensitiveKind): { bg: string; glyph: string } {
  switch (kind) {
    case "ethereum":
      return { bg: "#627EEA", glyph: "◆" };
    case "bitcoin":
      return { bg: "#F7931A", glyph: "₿" };
    case "tron":
      return { bg: "#E50914", glyph: "T" };
    case "solana":
      return { bg: "linear-gradient(135deg,#9945FF,#14F195)", glyph: "S" };
    case "litecoin":
      return { bg: "#345D9D", glyph: "Ł" };
    case "bankCard":
      return { bg: "#0ea5e9", glyph: "💳" };
  }
}

export function highlightMatches(text: string, terms: string[]): React.ReactNode {
  if (!terms.length) return text;
  const escaped = terms.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  const re = new RegExp(`(${escaped.join("|")})`, "gi");
  const split = text.split(re);
  return split.map((part, idx) =>
    terms.some((w) => w.toLowerCase() === part.toLowerCase()) ? (
      <mark key={idx} className="hit">
        {part}
      </mark>
    ) : (
      <React.Fragment key={idx}>{part}</React.Fragment>
    )
  );
}

interface CardItemProps {
  item: ClipItemView;
  selected: boolean;
  shortcutNumber?: number; // 1..9
  searchTerms: string[];
  lang: AppLanguage;
  shelfMode: boolean;
  clotheslineEnabled: boolean;
  onSelect: () => void;
  onPaste: () => void;
  onFavorite: () => void;
  onPreview: () => void;
  onDelete: () => void;
  onPinToScreen: () => void;
  onToggleClothesline: () => void;
  onOpenTamper: () => void;
}

export const CardItem: React.FC<CardItemProps> = ({
  item,
  selected,
  shortcutNumber,
  searchTerms,
  lang,
  shelfMode,
  clotheslineEnabled,
  onSelect,
  onPaste,
  onFavorite,
  onPreview,
  onDelete,
  onPinToScreen,
  onToggleClothesline,
  onOpenTamper,
}) => {
  const dict = t(lang);
  const srcName = item.source?.displayName || item.source?.processName || "Windows";
  const relTime = formatRelativeTime(item.createdAt, lang);
  const hasTranslation = Object.keys(item.translations || {}).length > 0;
  const firstTranslation = Object.values(item.translations || {})[0];
  const isTampered = Boolean(item.sensitive?.tampered);

  const hoverToolbar = (
    <div className="hover-actions" onClick={(e) => e.stopPropagation()}>
      <button
        className="hover-act-btn"
        title={item.isFavorite ? dict.unfavorite : dict.favorite}
        onClick={onFavorite}
      >
        <Star size={13} fill={item.isFavorite ? "#f59e0b" : "none"} color={item.isFavorite ? "#f59e0b" : "currentColor"} />
      </button>
      <button className="hover-act-btn" title={dict.preview} onClick={onPreview}>
        <Eye size={13} />
      </button>
      {item.kind === "image" && (
        <>
          <button className="hover-act-btn" title={dict.pinToScreen} onClick={onPinToScreen}>
            <Pin size={13} />
          </button>
          {clotheslineEnabled && (
            <button
              className="hover-act-btn"
              title={item.isOnClothesline ? dict.removeClothesline : dict.hangClothesline}
              onClick={onToggleClothesline}
            >
              <Shirt size={13} color={item.isOnClothesline ? "#3b82f6" : "currentColor"} />
            </button>
          )}
        </>
      )}
      <button className="hover-act-btn danger" title={dict.delete} onClick={onDelete}>
        <Trash2 size={13} />
      </button>
    </div>
  );

  // 1. Tampered Address Card
  if (isTampered && item.sensitive) {
    return (
      <div
        className={`clip-card tampered-card ${selected ? "selected" : ""} ${shelfMode ? "shelf-card" : ""}`}
        onClick={onSelect}
        onDoubleClick={onPaste}
      >
        {hoverToolbar}
        <div className="card-header" style={{ color: "#f87171" }}>
          <span className="card-source">
            <AlertTriangle size={14} />
            <strong>{dict.tamperedSource}</strong>
          </span>
          <span>{relTime}</span>
        </div>
        <div
          style={{
            fontFamily: "var(--font-mono)",
            fontSize: 12.5,
            textDecoration: "line-through",
            textDecorationColor: "rgba(239,68,68,0.85)",
            wordBreak: "break-all",
            marginBottom: 6,
            opacity: 0.85,
          }}
        >
          {item.sensitive.normalized}
        </div>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6, fontSize: 11, color: "#fca5a5" }}>
          <span>{dict.tamperedHint}</span>
          <button
            className="pill-btn danger"
            style={{ padding: "2px 8px", fontSize: 10.5 }}
            onClick={(e) => {
              e.stopPropagation();
              onOpenTamper();
            }}
          >
            {dict.viewDetails}
          </button>
        </div>
      </div>
    );
  }

  // 2. Color Card
  if (item.kind === "color" && item.colorInfo) {
    const c = item.colorInfo;
    const fg = c.isDark ? "#ffffff" : "#111827";
    const subFg = c.isDark ? "rgba(255,255,255,0.75)" : "rgba(17,24,39,0.7)";
    return (
      <div
        className={`clip-card ${selected ? "selected" : ""} ${shelfMode ? "shelf-card" : ""}`}
        style={{
          background: c.hex,
          color: fg,
          borderColor: selected ? "var(--accent)" : "rgba(128,128,128,0.22)",
        }}
        onClick={onSelect}
        onDoubleClick={onPaste}
      >
        {hoverToolbar}
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0 }}>
            <div
              style={{
                width: 36,
                height: 36,
                borderRadius: 10,
                background: c.hex,
                border: `2px solid ${c.isDark ? "rgba(255,255,255,0.35)" : "rgba(0,0,0,0.18)"}`,
                flexShrink: 0,
              }}
            />
            <div style={{ minWidth: 0 }}>
              <div style={{ fontFamily: "var(--font-mono)", fontSize: 17, fontWeight: 700, letterSpacing: "0.02em" }}>
                {c.hex}
              </div>
              <div style={{ fontSize: 11, color: subFg, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                {c.rgbString} · {srcName} · {relTime}
              </div>
            </div>
          </div>
          {shortcutNumber && (
            <span className="keycap primary-cap" style={{ background: "rgba(0,0,0,0.28)", color: "#fff", borderColor: "rgba(255,255,255,0.25)" }}>
              ^{shortcutNumber}
            </span>
          )}
        </div>
      </div>
    );
  }

  // 3. Guarded Sensitive Address Card
  if (item.sensitive) {
    const meta = chainBadgeMeta(item.sensitive.kind);
    const groups = groupAddressBy4(item.sensitive.normalized);
    return (
      <div
        className={`clip-card ${selected ? "selected" : ""} ${shelfMode ? "shelf-card" : ""}`}
        onClick={onSelect}
        onDoubleClick={onPaste}
      >
        {hoverToolbar}
        <div className="card-header">
          <div className="card-source">
            <span
              style={{
                width: 22,
                height: 22,
                borderRadius: item.sensitive.kind === "bankCard" ? 6 : 999,
                background: meta.bg,
                color: "#fff",
                display: "inline-flex",
                alignItems: "center",
                justifyContent: "center",
                fontSize: 11,
                fontWeight: 700,
              }}
            >
              {meta.glyph}
            </span>
            <strong style={{ color: "var(--text-primary)" }}>
              {sensitiveKindLabel(item.sensitive.kind, lang)}
            </strong>
            <span>· {relTime}</span>
          </div>
          <div className="card-meta-right">
            <span
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 3,
                padding: "1px 6px",
                borderRadius: 999,
                fontSize: 10,
                fontWeight: 600,
                background: item.isCurrentlyGuarded ? "rgba(34,197,94,0.2)" : "var(--chip-bg)",
                color: item.isCurrentlyGuarded ? "#4ade80" : "var(--text-secondary)",
              }}
            >
              <ShieldCheck size={11} />
              {item.isCurrentlyGuarded ? dict.guardingBadge : dict.verifiedBadge}
            </span>
            {shortcutNumber && <span className="keycap primary-cap">^{shortcutNumber}</span>}
          </div>
        </div>
        <div style={{ fontFamily: "var(--font-mono)", fontSize: 12.5, lineHeight: 1.55, wordBreak: "break-all" }}>
          {groups.map((g, i) => {
            const strong = i < 2 || i >= groups.length - 2;
            return (
              <span key={i} style={{ fontWeight: strong ? 700 : 400, marginRight: 5 }}>
                {g}
              </span>
            );
          })}
        </div>
      </div>
    );
  }

  // 4. Link Card
  if (item.kind === "link") {
    const domain = item.linkDomain || "link";
    const initial = domain.charAt(0).toUpperCase();
    return (
      <div
        className={`clip-card ${selected ? "selected" : ""} ${shelfMode ? "shelf-card" : ""}`}
        onClick={onSelect}
        onDoubleClick={onPaste}
      >
        {hoverToolbar}
        <div style={{ display: "flex", gap: 10, alignItems: "flex-start" }}>
          <div
            style={{
              width: 36,
              height: 36,
              borderRadius: 10,
              background: hashColor(domain),
              color: "#fff",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              fontSize: 16,
              fontWeight: 700,
              flexShrink: 0,
            }}
          >
            {initial}
          </div>
          <div style={{ flex: 1, minWidth: 0 }}>
            <div className="card-header" style={{ marginBottom: 3 }}>
              <span className="card-source">
                <strong style={{ color: "var(--text-primary)" }}>{domain}</strong>
                <span>· {relTime}</span>
              </span>
              <div className="card-meta-right">
                {item.isFavorite && <Star size={11} fill="#f59e0b" color="#f59e0b" />}
                {shortcutNumber && <span className="keycap primary-cap">^{shortcutNumber}</span>}
              </div>
            </div>
            {item.linkTitle && (
              <div style={{ fontSize: 13, fontWeight: 600, marginBottom: 2, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                {highlightMatches(item.linkTitle, searchTerms)}
              </div>
            )}
            <div style={{ fontSize: 11.5, color: "var(--text-secondary)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
              {highlightMatches(item.text || "", searchTerms)}
            </div>
          </div>
        </div>
      </div>
    );
  }

  // 5. Image Card
  if (item.kind === "image" && item.image) {
    const ratio = item.image.width / Math.max(1, item.image.height);
    const clampedRatio = Math.max(1.33, Math.min(3.2, ratio));
    const useCover = ratio >= 1.25 && ratio <= 3.3;
    return (
      <div
        className={`clip-card ${selected ? "selected" : ""} ${shelfMode ? "shelf-card" : ""}`}
        style={{ padding: 7 }}
        onClick={onSelect}
        onDoubleClick={onPaste}
      >
        {hoverToolbar}
        <div
          style={{
            width: "100%",
            aspectRatio: shelfMode ? "16 / 10" : `${clampedRatio}`,
            maxHeight: shelfMode ? 120 : 210,
            borderRadius: 10,
            overflow: "hidden",
            background: "rgba(128,128,128,0.12)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            marginBottom: 6,
          }}
        >
          {item.imageDataUrl && (
            <img
              src={item.imageDataUrl}
              alt="Clipboard"
              style={{
                width: "100%",
                height: "100%",
                objectFit: useCover ? "cover" : "contain",
              }}
            />
          )}
        </div>
        <div className="card-header" style={{ marginBottom: 0, padding: "0 4px" }}>
          <span className="card-source">
            <span>{srcName}</span>
            <span>· {item.image.width}×{item.image.height}</span>
            <span>· {relTime}</span>
          </span>
          <div className="card-meta-right">
            {item.isOnClothesline && <Shirt size={11} color="#3b82f6" />}
            {item.isFavorite && <Star size={11} fill="#f59e0b" color="#f59e0b" />}
            {shortcutNumber && <span className="keycap primary-cap">^{shortcutNumber}</span>}
          </div>
        </div>
      </div>
    );
  }

  // 6. File Card
  if (item.kind === "file") {
    const allMissing = item.filesExist.length > 0 && item.filesExist.every((e) => !e);
    const firstPath = item.filePaths[0] || "";
    const fileName = firstPath.split(/[\\/]/).pop() || firstPath;
    const extraCount = item.filePaths.length - 1;
    return (
      <div
        className={`clip-card ${selected ? "selected" : ""} ${shelfMode ? "shelf-card" : ""}`}
        onClick={onSelect}
        onDoubleClick={onPaste}
      >
        {hoverToolbar}
        <div className="card-header">
          <span className="card-source">
            <span className="source-badge" style={{ background: hashColor(srcName) }}>
              {srcName.charAt(0).toUpperCase()}
            </span>
            <span>{srcName}</span>
            <span>· {relTime}</span>
          </span>
          <div className="card-meta-right">
            {item.isFavorite && <Star size={11} fill="#f59e0b" color="#f59e0b" />}
            {shortcutNumber && <span className="keycap primary-cap">^{shortcutNumber}</span>}
          </div>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
          <div
            style={{
              width: 34,
              height: 34,
              borderRadius: 9,
              background: "var(--chip-bg)",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              opacity: allMissing ? 0.4 : 1,
              flexShrink: 0,
            }}
          >
            {extraCount > 0 ? <Folder size={17} /> : <FileText size={17} />}
          </div>
          <div style={{ minWidth: 0, flex: 1 }}>
            <div
              style={{
                fontSize: 13,
                fontWeight: 600,
                textDecoration: allMissing ? "line-through" : "none",
                color: allMissing ? "var(--text-muted)" : "var(--text-primary)",
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {fileName}
              {extraCount > 0 ? (lang === "en" ? ` +${extraCount} more` : ` 等 ${item.filePaths.length} 个文件`) : ""}
            </div>
            <div style={{ fontSize: 11, color: "var(--text-muted)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
              {allMissing
                ? item.filePaths.length > 1
                  ? dict.filesMissing
                  : dict.fileMissing
                : firstPath}
            </div>
          </div>
        </div>
      </div>
    );
  }

  // 7. Code Card
  if (item.kind === "code") {
    return (
      <div
        className={`clip-card code-card ${selected ? "selected" : ""} ${shelfMode ? "shelf-card" : ""}`}
        onClick={onSelect}
        onDoubleClick={onPaste}
      >
        {hoverToolbar}
        <div className="card-header" style={{ color: "rgba(229,231,235,0.68)" }}>
          <span className="card-source">
            <span className="source-badge" style={{ background: hashColor(srcName) }}>
              {srcName.charAt(0).toUpperCase()}
            </span>
            <span>{srcName}</span>
            <span>· {relTime}</span>
          </span>
          <div className="card-meta-right">
            {item.codeLanguage && <span className="lang-pill">{item.codeLanguage}</span>}
            {item.isFavorite && <Star size={11} fill="#f59e0b" color="#f59e0b" />}
            {shortcutNumber && <span className="keycap primary-cap">^{shortcutNumber}</span>}
          </div>
        </div>
        <div className="card-code-body">
          <SyntaxCode code={(item.text || "").slice(0, 500)} />
        </div>
      </div>
    );
  }

  // 8. Default Text Card
  return (
    <div
      className={`clip-card ${selected ? "selected" : ""} ${shelfMode ? "shelf-card" : ""}`}
      onClick={onSelect}
      onDoubleClick={onPaste}
    >
      {hoverToolbar}
      <div className="card-header">
        <span className="card-source">
          <span className="source-badge" style={{ background: hashColor(srcName) }}>
            {srcName.charAt(0).toUpperCase()}
          </span>
          <strong style={{ fontWeight: 600 }}>{srcName}</strong>
          <span>· {relTime}</span>
        </span>
        <div className="card-meta-right">
          {hasTranslation && <span className="trans-badge">译</span>}
          {item.isFavorite && <Star size={11} fill="#f59e0b" color="#f59e0b" />}
          {shortcutNumber && <span className="keycap primary-cap">^{shortcutNumber}</span>}
        </div>
      </div>
      <div className="card-text-body">
        {highlightMatches((item.text || "").slice(0, 400), searchTerms)}
      </div>
      {hasTranslation && firstTranslation && !shelfMode && (
        <div
          style={{
            marginTop: 5,
            paddingLeft: 7,
            borderLeft: "2px solid rgba(59,130,246,0.6)",
            fontSize: 12,
            color: "var(--text-secondary)",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
            display: "flex",
            alignItems: "center",
            gap: 4,
          }}
        >
          <Sparkles size={11} color="#60a5fa" style={{ flexShrink: 0 }} />
          <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{firstTranslation}</span>
        </div>
      )}
    </div>
  );
};

import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ShieldAlert, RotateCcw, Check } from "lucide-react";
import { TamperAlert } from "../types";
import { sensitiveKindLabel } from "../i18n";

function renderDiffAddress(original: string, replacement: string, isReplacement: boolean) {
  let firstDiff = 0;
  while (
    firstDiff < original.length &&
    firstDiff < replacement.length &&
    original[firstDiff] === replacement[firstDiff]
  ) {
    firstDiff++;
  }
  let lastOrig = original.length - 1;
  let lastRep = replacement.length - 1;
  while (lastOrig >= firstDiff && lastRep >= firstDiff && original[lastOrig] === replacement[lastRep]) {
    lastOrig--;
    lastRep--;
  }

  const target = isReplacement ? replacement : original;
  const diffEnd = isReplacement ? lastRep : lastOrig;

  return (
    <span style={{ fontFamily: "var(--font-mono)", fontSize: 14.5, letterSpacing: "0.04em", wordBreak: "break-all" }}>
      {target.split("").map((ch, idx) => {
        const isDiff = isReplacement && idx >= firstDiff && idx <= diffEnd;
        const isEdge = idx < 8 || idx >= target.length - 6;
        return (
          <span
            key={idx}
            style={{
              fontWeight: isEdge ? 700 : 400,
              background: isDiff ? "rgba(239, 68, 68, 0.38)" : "transparent",
              borderRadius: isDiff ? 2 : 0,
              marginRight: (idx + 1) % 4 === 0 ? 5 : 0,
            }}
          >
            {ch}
          </span>
        );
      })}
    </span>
  );
}

export const TamperAlertView: React.FC = () => {
  const [alert, setAlert] = useState<TamperAlert | null>(null);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", "dark");
    invoke<TamperAlert | null>("get_tamper_alert").then(setAlert);
    const un = listen<TamperAlert>("cubby://tamper-alert", (e) => setAlert(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  if (!alert) {
    return null;
  }

  return (
    <div style={{ width: "100%", height: "100%", padding: 10 }}>
      <div
        style={{
          width: "100%",
          height: "100%",
          borderRadius: 20,
          background: "rgba(32, 16, 19, 0.96)",
          border: "1.5px solid rgba(239, 68, 68, 0.65)",
          boxShadow: "0 0 0 6px rgba(239, 68, 68, 0.16), 0 18px 46px rgba(0, 0, 0, 0.5)",
          padding: "20px 22px",
          display: "flex",
          flexDirection: "column",
          justifyContent: "space-between",
          color: "#f9fafb",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 14 }}>
          <div
            style={{
              width: 44,
              height: 44,
              borderRadius: 13,
              background: "rgba(239, 68, 68, 0.25)",
              border: "1px solid rgba(239, 68, 68, 0.55)",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              color: "#f87171",
              flexShrink: 0,
            }}
          >
            <ShieldAlert size={24} />
          </div>
          <div>
            <div style={{ fontSize: 17, fontWeight: 700 }}>
              剪贴板中的{sensitiveKindLabel(alert.kind, "zh-hans")}被替换了
            </div>
            <div style={{ fontSize: 12, color: "rgba(255,255,255,0.72)", marginTop: 2 }}>
              前台应用（{alert.sourceApp || "当前应用"}）未切换，{(alert.elapsedMs / 1000).toFixed(2)} 秒内地址发生了变化。请仔细核对后再粘贴。
            </div>
          </div>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 10, margin: "12px 0" }}>
          <div
            style={{
              padding: "10px 12px",
              borderRadius: 11,
              background: "rgba(34, 197, 94, 0.12)",
              border: "1px solid rgba(34, 197, 94, 0.35)",
            }}
          >
            <div style={{ fontSize: 11, fontWeight: 600, color: "#4ade80", marginBottom: 4 }}>
              你复制的原地址
            </div>
            {renderDiffAddress(alert.originalValue, alert.replacementValue, false)}
          </div>

          <div
            style={{
              padding: "10px 12px",
              borderRadius: 11,
              background: "rgba(239, 68, 68, 0.14)",
              border: "1px solid rgba(239, 68, 68, 0.42)",
            }}
          >
            <div style={{ fontSize: 11, fontWeight: 600, color: "#f87171", marginBottom: 4 }}>
              现在剪贴板里的地址（红色标出差异）
            </div>
            {renderDiffAddress(alert.originalValue, alert.replacementValue, true)}
          </div>
        </div>

        <div style={{ display: "flex", justifyContent: "flex-end", gap: 10 }}>
          <button
            className="pill-btn secondary"
            style={{ height: 34, padding: "0 14px", borderRadius: 10, fontSize: 12.5 }}
            onClick={() => invoke("resolve_tamper", { restore: false })}
          >
            <Check size={14} /> 是我自己换的
          </button>
          <button
            className="pill-btn primary"
            style={{ height: 34, padding: "0 16px", borderRadius: 10, fontSize: 12.5, background: "#22c55e" }}
            onClick={() => invoke("resolve_tamper", { restore: true })}
          >
            <RotateCcw size={14} /> 恢复我复制的地址
          </button>
        </div>
      </div>
    </div>
  );
};

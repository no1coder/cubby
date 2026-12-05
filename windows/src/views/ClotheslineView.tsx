import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { X, Copy, Pin } from "lucide-react";
import { ClipItemView } from "../types";

export const ClotheslineView: React.FC = () => {
  const [items, setItems] = useState<ClipItemView[]>([]);
  const [toast, setToast] = useState<string | null>(null);

  const load = () => {
    invoke<ClipItemView[]>("get_clothesline_items").then(setItems).catch(console.error);
  };

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", "dark");
    load();
    const un = listen("cubby://clothesline-updated", load);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") invoke("hide_clothesline");
    };
    window.addEventListener("keydown", onKey);
    return () => {
      un.then((f) => f());
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const flash = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast(null), 1600);
  };

  return (
    <div
      style={{
        width: "100%",
        height: "100%",
        position: "relative",
        overflow: "hidden",
        background: "linear-gradient(180deg, rgba(16,18,24,0.52) 0%, rgba(16,18,24,0.12) 78%, transparent 100%)",
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget) invoke("hide_clothesline");
      }}
    >
      {/* Drooping Rope SVG */}
      <svg
        width="100%"
        height="85"
        viewBox="0 0 1440 85"
        preserveAspectRatio="none"
        style={{ position: "absolute", top: 0, left: 0, pointerEvents: "none" }}
      >
        <path
          d="M -10 26 Q 720 62 1450 26"
          fill="none"
          stroke="rgba(222, 196, 158, 0.85)"
          strokeWidth="3"
          strokeLinecap="round"
        />
        <path
          d="M -10 28 Q 720 64 1450 28"
          fill="none"
          stroke="rgba(0, 0, 0, 0.35)"
          strokeWidth="2"
        />
      </svg>

      {/* Photos Hanging on the Rope */}
      <div
        style={{
          display: "flex",
          justifyContent: "center",
          alignItems: "flex-start",
          gap: 18,
          paddingTop: 32,
          paddingLeft: 24,
          paddingRight: 24,
        }}
      >
        {items.length === 0 ? (
          <div
            style={{
              marginTop: 46,
              padding: "10px 18px",
              borderRadius: 999,
              background: "rgba(18, 20, 28, 0.84)",
              border: "1px solid rgba(255,255,255,0.14)",
              fontSize: 12.5,
              color: "rgba(255,255,255,0.85)",
            }}
          >
            晾衣绳上还没有图片 · 在主面板选中图片按 Ctrl+L 挂到这里（最多 12 张）
          </div>
        ) : (
          items.map((it, i) => {
            const centerOffset = i - (items.length - 1) / 2;
            const norm = items.length > 1 ? centerOffset / ((items.length - 1) / 2) : 0;
            const sag = Math.round((1 - norm * norm) * 16);
            const tiltA = i % 2 === 0 ? "-1.8deg" : "1.6deg";
            const tiltB = i % 2 === 0 ? "1.4deg" : "-1.5deg";
            return (
              <div
                key={it.id}
                className="clothespin-photo"
                style={
                  {
                    marginTop: sag,
                    position: "relative",
                    cursor: "pointer",
                    "--tilt-a": tiltA,
                    "--tilt-b": tiltB,
                    animationDelay: `${(i * 0.45).toFixed(2)}s`,
                  } as React.CSSProperties
                }
                onDoubleClick={() => {
                  invoke("paste_item", { id: it.id, plainText: false, copyOnly: true });
                  flash("已复制图片到剪贴板");
                }}
              >
                {/* Wooden Clothespin */}
                <div
                  style={{
                    width: 11,
                    height: 26,
                    borderRadius: 3,
                    background: "linear-gradient(180deg, #deb887, #b5834b)",
                    border: "1px solid rgba(80, 48, 18, 0.5)",
                    boxShadow: "0 2px 5px rgba(0,0,0,0.4)",
                    position: "absolute",
                    top: -15,
                    left: "50%",
                    transform: "translateX(-50%)",
                    zIndex: 5,
                  }}
                />
                {/* Polaroid Frame */}
                <div
                  style={{
                    background: "#ffffff",
                    padding: "6px 6px 22px 6px",
                    borderRadius: 6,
                    boxShadow: "0 12px 26px rgba(0,0,0,0.42)",
                    width: 158,
                    position: "relative",
                  }}
                >
                  <button
                    title="从绳上取下"
                    onClick={(e) => {
                      e.stopPropagation();
                      invoke("toggle_clothesline_item", { id: it.id });
                    }}
                    style={{
                      position: "absolute",
                      top: -7,
                      left: -7,
                      width: 22,
                      height: 22,
                      borderRadius: 999,
                      border: "none",
                      background: "rgba(24,25,33,0.9)",
                      color: "#fff",
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "center",
                      cursor: "pointer",
                      zIndex: 10,
                    }}
                  >
                    <X size={12} />
                  </button>
                  <button
                    title="贴到屏幕"
                    onClick={(e) => {
                      e.stopPropagation();
                      invoke("pin_item_to_screen", { id: it.id });
                    }}
                    style={{
                      position: "absolute",
                      top: -7,
                      right: -7,
                      width: 22,
                      height: 22,
                      borderRadius: 999,
                      border: "none",
                      background: "rgba(59,130,246,0.92)",
                      color: "#fff",
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "center",
                      cursor: "pointer",
                      zIndex: 10,
                    }}
                  >
                    <Pin size={11} />
                  </button>
                  <div
                    style={{
                      width: "100%",
                      height: 112,
                      background: "#111827",
                      borderRadius: 3,
                      overflow: "hidden",
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "center",
                    }}
                  >
                    {it.imageDataUrl && (
                      <img
                        src={it.imageDataUrl}
                        alt="Hanging"
                        style={{ width: "100%", height: "100%", objectFit: "cover" }}
                      />
                    )}
                  </div>
                  <div
                    style={{
                      position: "absolute",
                      bottom: 4,
                      left: 8,
                      right: 8,
                      fontSize: 10,
                      color: "#4b5563",
                      display: "flex",
                      justifyContent: "space-between",
                    }}
                  >
                    <span>
                      {it.image?.width}×{it.image?.height}
                    </span>
                    <Copy size={11} />
                  </div>
                </div>
              </div>
            );
          })
        )}
      </div>

      {/* Bottom Hint Capsule */}
      <div
        style={{
          position: "absolute",
          bottom: 12,
          left: "50%",
          transform: "translateX(-50%)",
          padding: "5px 14px",
          borderRadius: 999,
          background: "rgba(18, 20, 28, 0.86)",
          border: "1px solid rgba(255,255,255,0.14)",
          color: "#f3f4f6",
          fontSize: 11.5,
          display: "flex",
          alignItems: "center",
          gap: 10,
        }}
      >
        <span>{toast || "双击复制图片 | 右上角贴到屏幕 | 左上角 × 取下 | Esc 收起"}</span>
        <button
          className="pill-btn secondary"
          style={{ padding: "2px 8px", fontSize: 10.5 }}
          onClick={() => invoke("hide_clothesline")}
        >
          收起
        </button>
      </div>
    </div>
  );
};

import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { X } from "lucide-react";

export const PinnedImageView: React.FC<{ pinId?: string }> = ({ pinId: propPinId }) => {
  const params = new URLSearchParams(window.location.search);
  const pinId = propPinId || params.get("id") || "";
  const [dataUrl, setDataUrl] = useState<string | null>(null);
  const [opacity, setOpacity] = useState(1);

  useEffect(() => {
    if (pinId) {
      invoke<string | null>("get_pinned_image", { pinId }).then(setDataUrl);
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") getCurrentWindow().close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pinId]);

  return (
    <div
      style={{
        width: "100%",
        height: "100%",
        padding: 4,
        opacity,
        position: "relative",
        cursor: "move",
      }}
      onMouseDown={() => getCurrentWindow().startDragging()}
      onWheel={(e) => {
        if (e.ctrlKey) {
          setOpacity((o) => Math.max(0.25, Math.min(1, o - e.deltaY * 0.001)));
        }
      }}
    >
      <div
        style={{
          width: "100%",
          height: "100%",
          borderRadius: 10,
          overflow: "hidden",
          background: "#111827",
          boxShadow: "0 12px 32px rgba(0,0,0,0.45)",
          border: "1.5px solid rgba(255,255,255,0.22)",
          position: "relative",
        }}
      >
        {dataUrl && (
          <img
            src={dataUrl}
            alt="Pinned"
            draggable={false}
            style={{ width: "100%", height: "100%", objectFit: "contain", display: "block" }}
          />
        )}
        <button
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => getCurrentWindow().close()}
          title="关闭贴图 (Esc)"
          style={{
            position: "absolute",
            top: 8,
            right: 8,
            width: 24,
            height: 24,
            borderRadius: 999,
            border: "none",
            background: "rgba(0,0,0,0.68)",
            color: "#fff",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            cursor: "pointer",
          }}
        >
          <X size={13} />
        </button>
      </div>
    </div>
  );
};

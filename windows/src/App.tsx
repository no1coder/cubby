import React from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { MainPanel } from "./views/MainPanel";
import { SettingsView } from "./views/SettingsView";
import { TamperAlertView } from "./views/TamperAlertView";
import { ClotheslineView } from "./views/ClotheslineView";
import { ScreenshotView } from "./views/ScreenshotView";
import { PinnedImageView } from "./views/PinnedImageView";

function resolveWindowView(): { view: string; pinId?: string } {
  try {
    const label = getCurrentWindow().label;
    if (label === "settings") return { view: "settings" };
    if (label === "tamper") return { view: "tamper" };
    if (label === "clothesline") return { view: "clothesline" };
    if (label === "screenshot") return { view: "screenshot" };
    if (label.startsWith("pin-")) return { view: "pin", pinId: label };
    if (label === "main") return { view: "main" };
  } catch {
    // Fallback for plain browser preview
  }
  const params = new URLSearchParams(window.location.search);
  return { view: params.get("view") || "main", pinId: params.get("id") || undefined };
}

export const App: React.FC = () => {
  const { view, pinId } = resolveWindowView();

  switch (view) {
    case "settings":
      return <SettingsView />;
    case "tamper":
      return <TamperAlertView />;
    case "clothesline":
      return <ClotheslineView />;
    case "screenshot":
      return <ScreenshotView />;
    case "pin":
      return <PinnedImageView pinId={pinId} />;
    default:
      return <MainPanel />;
  }
};

export default App;

import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  Square,
  Circle,
  ArrowUpRight,
  Pencil,
  Highlighter,
  Grid3x3,
  Type,
  Hash,
  Undo2,
  Download,
  Pin,
  Check,
  X,
  ScanText,
  Languages,
  Loader2,
  Columns2,
  Copy,
  Settings,
} from "lucide-react";
import { OcrBlock, OcrResult, PanelStatePayload, TranslatedOcrBlock } from "../types";

type Tool = "select" | "rect" | "ellipse" | "arrow" | "pen" | "highlighter" | "mosaic" | "text" | "number";
type DragMode = "none" | "new" | "move" | "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se";

interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

interface DetectedWindow {
  x: number;
  y: number;
  width: number;
  height: number;
  title: string;
}

interface Annotation {
  tool: Exclude<Tool, "select">;
  color: string;
  size: number;
  points: { x: number; y: number }[];
  text?: string;
  number?: number;
}

const COLORS = ["#ef4444", "#f59e0b", "#22c55e", "#3b82f6", "#a855f7", "#ffffff", "#111827"];

const TARGET_LANGS = [
  { code: "zh-Hans", label: "简体中文" },
  { code: "en", label: "English" },
  { code: "ja", label: "日本語" },
  { code: "ko", label: "한국어" },
  { code: "zh-Hant", label: "繁體中文" },
];

function wrapTextLines(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string[] {
  if (!text) return [];
  const paragraphs = text.split("\n");
  const lines: string[] = [];
  for (const para of paragraphs) {
    if (!para) {
      lines.push("");
      continue;
    }
    let current = "";
    for (const ch of Array.from(para)) {
      const next = current + ch;
      if (ctx.measureText(next).width > maxWidth && current.length > 0) {
        lines.push(current);
        current = ch === " " ? "" : ch;
      } else {
        current = next;
      }
    }
    if (current) lines.push(current);
  }
  return lines;
}

function drawRoundedRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  const rad = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rad, y);
  ctx.arcTo(x + w, y, x + w, y + h, rad);
  ctx.arcTo(x + w, y + h, x, y + h, rad);
  ctx.arcTo(x, y + h, x, y, rad);
  ctx.arcTo(x, y, x + w, y, rad);
  ctx.closePath();
}

function hitTestSelectionHandle(pt: { x: number; y: number }, sel: Rect): DragMode {
  const pad = 7;
  const nearL = Math.abs(pt.x - sel.x) <= pad;
  const nearR = Math.abs(pt.x - (sel.x + sel.w)) <= pad;
  const nearT = Math.abs(pt.y - sel.y) <= pad;
  const nearB = Math.abs(pt.y - (sel.y + sel.h)) <= pad;
  const inX = pt.x >= sel.x - pad && pt.x <= sel.x + sel.w + pad;
  const inY = pt.y >= sel.y - pad && pt.y <= sel.y + sel.h + pad;

  if (nearL && nearT) return "nw";
  if (nearR && nearT) return "ne";
  if (nearL && nearB) return "sw";
  if (nearR && nearB) return "se";
  if (nearT && inX) return "n";
  if (nearB && inX) return "s";
  if (nearL && inY) return "w";
  if (nearR && inY) return "e";
  if (pt.x > sel.x && pt.x < sel.x + sel.w && pt.y > sel.y && pt.y < sel.y + sel.h) return "move";
  return "none";
}

function cursorForMode(mode: DragMode): string {
  switch (mode) {
    case "nw":
    case "se":
      return "nwse-resize";
    case "ne":
    case "sw":
      return "nesw-resize";
    case "n":
    case "s":
      return "ns-resize";
    case "e":
    case "w":
      return "ew-resize";
    case "move":
      return "move";
    default:
      return "crosshair";
  }
}

export const ScreenshotView: React.FC = () => {
  const [imgEl, setImgEl] = useState<HTMLImageElement | null>(null);
  const [detectedWindows, setDetectedWindows] = useState<DetectedWindow[]>([]);
  const [hoveredWin, setHoveredWin] = useState<(Rect & { title: string }) | null>(null);

  const [selection, setSelection] = useState<Rect | null>(null);
  const [dragMode, setDragMode] = useState<DragMode>("none");
  const [dragOrigin, setDragOrigin] = useState<{ x: number; y: number } | null>(null);
  const [dragStartSel, setDragStartSel] = useState<Rect | null>(null);
  const [hoverHandle, setHoverHandle] = useState<DragMode>("none");

  const [tool, setTool] = useState<Tool>("select");
  const [color, setColor] = useState("#ef4444");
  const [strokeSize] = useState(3);
  const [annotations, setAnnotations] = useState<Annotation[]>([]);
  const [draft, setDraft] = useState<Annotation | null>(null);
  const [numberSeq, setNumberSeq] = useState(1);
  const [cursorInfo, setCursorInfo] = useState<{ x: number; y: number; hex: string; rgb: string } | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  // OCR & In-Place Translation state
  const [ocrBusy, setOcrBusy] = useState(false);
  const [transPhase, setTransPhase] = useState<"idle" | "ocr" | "translating" | "done" | "error">("idle");
  const [transError, setTransError] = useState<string | null>(null);
  const [targetLang, setTargetLang] = useState<string>("zh-Hans");
  const [cachedOcrBlocks, setCachedOcrBlocks] = useState<OcrBlock[]>([]);
  const [translatedBlocks, setTranslatedBlocks] = useState<TranslatedOcrBlock[]>([]);
  const [showTranslated, setShowTranslated] = useState(true);
  const [curtainMode, setCurtainMode] = useState(false);
  const [curtainRatio, setCurtainRatio] = useState(0.5);
  const [draggingCurtain, setDraggingCurtain] = useState(false);
  const [peekingOriginal, setPeekingOriginal] = useState(false);
  const [hoveredBlock, setHoveredBlock] = useState<TranslatedOcrBlock | null>(null);

  const canvasRef = useRef<HTMLCanvasElement>(null);
  const hiddenCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const magnifierRef = useRef<HTMLCanvasElement>(null);
  const revealPendingRef = useRef<boolean>(false);

  const showToast = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 2000);
  };

  const resetTranslation = () => {
    setTransPhase("idle");
    setTransError(null);
    setCachedOcrBlocks([]);
    setTranslatedBlocks([]);
    setShowTranslated(true);
    setCurtainMode(false);
    setCurtainRatio(0.5);
    setPeekingOriginal(false);
    setHoveredBlock(null);
  };

  const loadLatestCapture = () => {
    setSelection(null);
    setHoveredWin(null);
    setDragMode("none");
    setDragOrigin(null);
    setDragStartSel(null);
    setTool("select");
    setAnnotations([]);
    setDraft(null);
    setNumberSeq(1);
    resetTranslation();
    setToast(null);

    invoke<{ dataUrl: string | null; windows?: DetectedWindow[] }>("get_screenshot_capture").then((res) => {
      if (!res.dataUrl) return;
      setDetectedWindows(res.windows || []);
      revealPendingRef.current = true;
      const im = new Image();
      im.onload = () => {
        const hc = document.createElement("canvas");
        hc.width = im.naturalWidth;
        hc.height = im.naturalHeight;
        const hctx = hc.getContext("2d");
        hctx?.drawImage(im, 0, 0);
        hiddenCanvasRef.current = hc;
        setImgEl(im);
      };
      im.src = res.dataUrl;
    });
  };

  useEffect(() => {
    invoke<PanelStatePayload>("get_panel_state")
      .then((st) => {
        if (st.settings.llm.targetLanguage) {
          setTargetLang(st.settings.llm.targetLanguage);
        }
      })
      .catch(() => {});

    loadLatestCapture();

    const unlisten = listen("cubby://screenshot-ready-to-load", () => {
      loadLatestCapture();
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  const cropSelectionDataUrl = (): string | null => {
    if (!imgEl || !selection || selection.w < 4 || selection.h < 4) return null;
    const scaleX = imgEl.naturalWidth / window.innerWidth;
    const scaleY = imgEl.naturalHeight / window.innerHeight;
    const out = document.createElement("canvas");
    out.width = Math.max(1, Math.round(selection.w * scaleX));
    out.height = Math.max(1, Math.round(selection.h * scaleY));
    const ctx = out.getContext("2d");
    if (!ctx) return null;
    ctx.drawImage(
      imgEl,
      selection.x * scaleX,
      selection.y * scaleY,
      selection.w * scaleX,
      selection.h * scaleY,
      0,
      0,
      out.width,
      out.height
    );
    return out.toDataURL("image/png");
  };

  const drawTranslatedBlocks = (
    ctx: CanvasRenderingContext2D,
    blocks: TranslatedOcrBlock[],
    sel: Rect,
    scaleX: number,
    scaleY: number,
    inExportSpace: boolean
  ) => {
    for (const b of blocks) {
      const bx = inExportSpace ? b.x : sel.x + b.x / scaleX;
      const by = inExportSpace ? b.y : sel.y + b.y / scaleY;
      const bw = inExportSpace ? b.width : b.width / scaleX;
      const bh = inExportSpace ? b.height : b.height / scaleY;
      const blh = inExportSpace ? b.lineHeight : b.lineHeight / scaleY;

      const pad = Math.max(inExportSpace ? 3 : 2, blh * 0.14);
      const rx = bx - pad;
      const ry = by - pad;
      const rw = bw + pad * 2;
      const rh = bh + pad * 2;

      let fontSize = Math.max(inExportSpace ? 12 : 10, Math.round(blh * 0.84));
      const minFont = Math.max(inExportSpace ? 10 : 8.5, Math.round(fontSize * 0.68));
      let lines: string[] = [];
      let lineStep = fontSize * 1.24;

      while (fontSize >= minFont) {
        ctx.font = `500 ${fontSize}px "Microsoft YaHei UI", "Segoe UI", system-ui, sans-serif`;
        lines = wrapTextLines(ctx, b.translated, Math.max(bw, fontSize * 2));
        lineStep = fontSize * 1.24;
        if (lines.length * lineStep <= rh + fontSize * 0.45) break;
        fontSize -= 1;
      }

      const finalH = Math.max(rh, lines.length * lineStep + pad);
      ctx.save();
      if (b.isSolidBg) {
        ctx.fillStyle = b.bgColor;
        drawRoundedRect(ctx, rx, ry, rw, finalH, 3);
        ctx.fill();
      } else {
        ctx.globalAlpha = 0.88;
        ctx.fillStyle = b.bgColor;
        drawRoundedRect(ctx, rx - 2, ry - 2, rw + 4, finalH + 4, 6);
        ctx.fill();
        ctx.globalAlpha = 1;
      }

      ctx.fillStyle = b.fgColor;
      ctx.font = `500 ${fontSize}px "Microsoft YaHei UI", "Segoe UI", system-ui, sans-serif`;
      ctx.textBaseline = "top";
      const totalTextH = lines.length * lineStep;
      const startY = ry + Math.max(pad * 0.5, (finalH - totalTextH) / 2);
      lines.forEach((line, idx) => {
        ctx.fillText(line, bx, startY + idx * lineStep);
      });

      if (!inExportSpace && hoveredBlock?.id === b.id) {
        ctx.strokeStyle = "rgba(59, 130, 246, 0.85)";
        ctx.lineWidth = 1.5;
        drawRoundedRect(ctx, rx, ry, rw, finalH, 4);
        ctx.stroke();
      }
      ctx.restore();
    }
  };

  const drawAnnotation = (ctx: CanvasRenderingContext2D, a: Annotation, sourceImg: HTMLImageElement) => {
    ctx.save();
    ctx.strokeStyle = a.color;
    ctx.fillStyle = a.color;
    ctx.lineWidth = a.size;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    const p0 = a.points[0];
    const p1 = a.points[a.points.length - 1] || p0;

    if (a.tool === "rect") {
      ctx.strokeRect(p0.x, p0.y, p1.x - p0.x, p1.y - p0.y);
    } else if (a.tool === "ellipse") {
      ctx.beginPath();
      ctx.ellipse(
        (p0.x + p1.x) / 2,
        (p0.y + p1.y) / 2,
        Math.abs(p1.x - p0.x) / 2,
        Math.abs(p1.y - p0.y) / 2,
        0,
        0,
        Math.PI * 2
      );
      ctx.stroke();
    } else if (a.tool === "arrow") {
      const headLen = 12 + a.size * 2;
      const angle = Math.atan2(p1.y - p0.y, p1.x - p0.x);
      ctx.beginPath();
      ctx.moveTo(p0.x, p0.y);
      ctx.lineTo(p1.x, p1.y);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(p1.x, p1.y);
      ctx.lineTo(p1.x - headLen * Math.cos(angle - Math.PI / 6), p1.y - headLen * Math.sin(angle - Math.PI / 6));
      ctx.lineTo(p1.x - headLen * Math.cos(angle + Math.PI / 6), p1.y - headLen * Math.sin(angle + Math.PI / 6));
      ctx.closePath();
      ctx.fill();
    } else if (a.tool === "pen" || a.tool === "highlighter") {
      if (a.tool === "highlighter") {
        ctx.globalAlpha = 0.42;
        ctx.lineWidth = a.size * 5;
      }
      ctx.beginPath();
      a.points.forEach((pt, idx) => {
        if (idx === 0) ctx.moveTo(pt.x, pt.y);
        else ctx.lineTo(pt.x, pt.y);
      });
      ctx.stroke();
    } else if (a.tool === "mosaic") {
      const x = Math.min(p0.x, p1.x);
      const y = Math.min(p0.y, p1.y);
      const w = Math.max(1, Math.abs(p1.x - p0.x));
      const h = Math.max(1, Math.abs(p1.y - p0.y));
      const block = 12;
      const scaleX = sourceImg.naturalWidth / window.innerWidth;
      const scaleY = sourceImg.naturalHeight / window.innerHeight;
      const hc = hiddenCanvasRef.current?.getContext("2d");
      if (hc) {
        for (let py = y; py < y + h; py += block) {
          for (let px = x; px < x + w; px += block) {
            const sx = Math.min(sourceImg.naturalWidth - 1, Math.max(0, Math.round(px * scaleX)));
            const sy = Math.min(sourceImg.naturalHeight - 1, Math.max(0, Math.round(py * scaleY)));
            const d = hc.getImageData(sx, sy, 1, 1).data;
            ctx.fillStyle = `rgb(${d[0]},${d[1]},${d[2]})`;
            ctx.fillRect(px, py, Math.min(block, x + w - px), Math.min(block, y + h - py));
          }
        }
      }
    } else if (a.tool === "text" && a.text) {
      ctx.font = `600 ${14 + a.size * 2}px "Segoe UI", "Microsoft YaHei UI", sans-serif`;
      ctx.fillText(a.text, p0.x, p0.y);
    } else if (a.tool === "number" && a.number !== undefined) {
      const r = 13;
      ctx.beginPath();
      ctx.arc(p0.x, p0.y, r, 0, Math.PI * 2);
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.strokeStyle = "#ffffff";
      ctx.stroke();
      ctx.fillStyle = "#ffffff";
      ctx.font = `700 14px "Segoe UI", sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(a.number), p0.x, p0.y + 1);
    }
    ctx.restore();
  };

  // Draw live 15x15 Snipaste pixel magnifier
  useEffect(() => {
    const mag = magnifierRef.current;
    const hc = hiddenCanvasRef.current;
    if (!mag || !hc || !imgEl || !cursorInfo) return;
    const ctx = mag.getContext("2d");
    if (!ctx) return;

    const cells = 15;
    const cellPx = 8;
    mag.width = cells * cellPx;
    mag.height = cells * cellPx;
    ctx.imageSmoothingEnabled = false;

    const sx = Math.round((cursorInfo.x / window.innerWidth) * imgEl.naturalWidth);
    const sy = Math.round((cursorInfo.y / window.innerHeight) * imgEl.naturalHeight);
    const half = Math.floor(cells / 2);

    ctx.fillStyle = "#111827";
    ctx.fillRect(0, 0, mag.width, mag.height);
    ctx.drawImage(hc, sx - half, sy - half, cells, cells, 0, 0, mag.width, mag.height);

    // Subtle pixel grid
    ctx.strokeStyle = "rgba(255,255,255,0.12)";
    ctx.lineWidth = 0.5;
    for (let i = 1; i < cells; i++) {
      ctx.beginPath();
      ctx.moveTo(i * cellPx, 0);
      ctx.lineTo(i * cellPx, mag.height);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(0, i * cellPx);
      ctx.lineTo(mag.width, i * cellPx);
      ctx.stroke();
    }

    // Center pixel target highlight
    ctx.strokeStyle = "#38bdf8";
    ctx.lineWidth = 1.5;
    ctx.strokeRect(half * cellPx + 0.5, half * cellPx + 0.5, cellPx - 1, cellPx - 1);
  }, [cursorInfo, imgEl]);

  // Render crisp 1:1 HiDPI Snipaste-style overlay canvas, then reveal window ONLY after frame is painted!
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !imgEl) return;
    const dpr = window.devicePixelRatio || 1;
    const cssW = window.innerWidth;
    const cssH = window.innerHeight;
    const targetW = Math.round(cssW * dpr);
    const targetH = Math.round(cssH * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.drawImage(imgEl, 0, 0, cssW, cssH);

    // Active spotlight region: either confirmed selection or Snipaste-style hovered window!
    const activeRect = selection && selection.w >= 2 && selection.h >= 2 ? selection : hoveredWin;

    ctx.fillStyle = "rgba(0, 0, 0, 0.36)";
    if (!activeRect) {
      ctx.fillRect(0, 0, cssW, cssH);
      // Subtle Snipaste crosshair guides
      if (cursorInfo) {
        ctx.save();
        ctx.strokeStyle = "rgba(56, 189, 248, 0.55)";
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(0, cursorInfo.y + 0.5);
        ctx.lineTo(cssW, cursorInfo.y + 0.5);
        ctx.moveTo(cursorInfo.x + 0.5, 0);
        ctx.lineTo(cursorInfo.x + 0.5, cssH);
        ctx.stroke();
        ctx.restore();
      }
    } else {
      ctx.fillRect(0, 0, cssW, activeRect.y);
      ctx.fillRect(0, activeRect.y + activeRect.h, cssW, cssH - activeRect.y - activeRect.h);
      ctx.fillRect(0, activeRect.y, activeRect.x, activeRect.h);
      ctx.fillRect(activeRect.x + activeRect.w, activeRect.y, cssW - activeRect.x - activeRect.w, activeRect.h);

      const scaleX = imgEl.naturalWidth / cssW;
      const scaleY = imgEl.naturalHeight / cssH;

      // In-place Translation Layer (only when selection exists)
      if (selection && translatedBlocks.length > 0 && showTranslated && !peekingOriginal) {
        ctx.save();
        ctx.beginPath();
        if (curtainMode) {
          const splitX = selection.x + selection.w * curtainRatio;
          ctx.rect(splitX, selection.y, selection.x + selection.w - splitX, selection.h);
        } else {
          ctx.rect(selection.x, selection.y, selection.w, selection.h);
        }
        ctx.clip();
        drawTranslatedBlocks(ctx, translatedBlocks, selection, scaleX, scaleY, false);
        ctx.restore();
      }

      // User Annotations Layer
      if (selection) {
        ctx.save();
        ctx.beginPath();
        ctx.rect(selection.x, selection.y, selection.w, selection.h);
        ctx.clip();
        for (const a of annotations) drawAnnotation(ctx, a, imgEl);
        if (draft) drawAnnotation(ctx, draft, imgEl);
        ctx.restore();
      }

      // Curtain Split Divider Line
      if (selection && translatedBlocks.length > 0 && showTranslated && curtainMode && !peekingOriginal) {
        const splitX = selection.x + selection.w * curtainRatio;
        ctx.save();
        ctx.strokeStyle = "#ffffff";
        ctx.lineWidth = 2;
        ctx.shadowColor = "rgba(0,0,0,0.65)";
        ctx.shadowBlur = 6;
        ctx.beginPath();
        ctx.moveTo(splitX, selection.y);
        ctx.lineTo(splitX, selection.y + selection.h);
        ctx.stroke();
        ctx.restore();
      }

      // Snipaste crisp accent border
      ctx.strokeStyle = selection ? "#38bdf8" : "#60a5fa";
      ctx.lineWidth = selection ? 1.5 : 2;
      ctx.strokeRect(activeRect.x + 0.5, activeRect.y + 0.5, activeRect.w - 1, activeRect.h - 1);

      // 8 Snipaste resize handles on selection
      if (selection && dragMode === "none" && tool === "select") {
        const pts = [
          [selection.x, selection.y],
          [selection.x + selection.w / 2, selection.y],
          [selection.x + selection.w, selection.y],
          [selection.x, selection.y + selection.h / 2],
          [selection.x + selection.w, selection.y + selection.h / 2],
          [selection.x, selection.y + selection.h],
          [selection.x + selection.w / 2, selection.y + selection.h],
          [selection.x + selection.w, selection.y + selection.h],
        ];
        ctx.fillStyle = "#ffffff";
        ctx.strokeStyle = "#0284c7";
        ctx.lineWidth = 1.5;
        for (const [hx, hy] of pts) {
          ctx.beginPath();
          ctx.arc(hx, hy, 3.8, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
        }
      }
    }

    if (revealPendingRef.current) {
      revealPendingRef.current = false;
      requestAnimationFrame(() => {
        invoke("reveal_screenshot_window").catch(() => {});
      });
    }
  }, [
    imgEl,
    selection,
    hoveredWin,
    dragMode,
    tool,
    cursorInfo,
    annotations,
    draft,
    translatedBlocks,
    showTranslated,
    curtainMode,
    curtainRatio,
    peekingOriginal,
    hoveredBlock,
  ]);

  const runOcrExtract = async () => {
    if (translatedBlocks.length > 0 && showTranslated) {
      const txt = translatedBlocks.map((b) => b.translated).join("\n");
      await invoke("paste_custom_text", { text: txt, copyOnly: true });
      await invoke("save_text_as_new_item", { text: txt });
      showToast("已复制译文并存入历史");
      return;
    }
    const crop = cropSelectionDataUrl();
    if (!crop) return;
    setOcrBusy(true);
    try {
      const res = await invoke<OcrResult>("ocr_base64_image", {
        base64Png: crop,
        preferLang: "auto",
      });
      if (!res.fullText.trim()) {
        showToast("未在选区中识别到文字");
      } else {
        await invoke("paste_custom_text", { text: res.fullText, copyOnly: true });
        await invoke("save_text_as_new_item", { text: res.fullText });
        showToast(`已识别 ${res.blocks.length} 处文字并复制到剪贴板`);
      }
    } catch (err) {
      showToast(`识别失败：${err}`);
    } finally {
      setOcrBusy(false);
    }
  };

  const runTranslateRegion = async (overrideLang?: string, reuseBlocks?: OcrBlock[]) => {
    const lang = overrideLang || targetLang;
    setTransError(null);
    let blocks = reuseBlocks || [];

    if (blocks.length === 0) {
      const crop = cropSelectionDataUrl();
      if (!crop) return;
      setTransPhase("ocr");
      try {
        const preferOcr = lang.startsWith("zh") ? "en-US" : "auto";
        const ocrRes = await invoke<OcrResult>("ocr_base64_image", {
          base64Png: crop,
          preferLang: preferOcr,
        });
        if (ocrRes.blocks.length === 0) {
          setTransPhase("error");
          setTransError("未在选区中识别到文字");
          return;
        }
        blocks = ocrRes.blocks;
        setCachedOcrBlocks(blocks);
      } catch (err) {
        setTransPhase("error");
        setTransError(String(err));
        return;
      }
    }

    setTransPhase("translating");
    try {
      const translated = await invoke<TranslatedOcrBlock[]>("translate_ocr_blocks", {
        blocks,
        targetLang: lang,
      });
      setTranslatedBlocks(translated);
      setShowTranslated(true);
      setTransPhase("done");
    } catch (err) {
      setTransPhase("error");
      setTransError(String(err));
    }
  };

  const exportRegion = (saveFile: boolean, pinToScreen: boolean) => {
    if (!imgEl || !selection || selection.w < 4 || selection.h < 4) return;
    const scaleX = imgEl.naturalWidth / window.innerWidth;
    const scaleY = imgEl.naturalHeight / window.innerHeight;
    const out = document.createElement("canvas");
    out.width = Math.max(1, Math.round(selection.w * scaleX));
    out.height = Math.max(1, Math.round(selection.h * scaleY));
    const ctx = out.getContext("2d");
    if (!ctx) return;

    ctx.drawImage(
      imgEl,
      selection.x * scaleX,
      selection.y * scaleY,
      selection.w * scaleX,
      selection.h * scaleY,
      0,
      0,
      out.width,
      out.height
    );

    if (translatedBlocks.length > 0 && showTranslated) {
      drawTranslatedBlocks(ctx, translatedBlocks, selection, scaleX, scaleY, true);
    }

    ctx.save();
    ctx.scale(scaleX, scaleY);
    ctx.translate(-selection.x, -selection.y);
    for (const a of annotations) drawAnnotation(ctx, a, imgEl);
    ctx.restore();

    const dataUrl = out.toDataURL("image/png");
    invoke("finish_screenshot", {
      base64Png: dataUrl,
      copyToClipboard: true,
      saveFile,
      pinToScreen,
      replaceClotheslineId: null,
    });
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === " " && translatedBlocks.length > 0 && !e.repeat) {
        e.preventDefault();
        setPeekingOriginal(true);
        return;
      }
      if (e.key === "Escape") {
        if (transPhase === "ocr" || transPhase === "translating") {
          setTransPhase("idle");
          return;
        }
        invoke("close_screenshot");
        return;
      }
      if (e.key === "Enter" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "c")) {
        e.preventDefault();
        exportRegion(false, false);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
        e.preventDefault();
        setSelection({ x: 0, y: 0, w: window.innerWidth, h: window.innerHeight });
        setHoveredWin(null);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (annotations.length > 0) {
          setAnnotations((prev) => prev.slice(0, -1));
        } else if (translatedBlocks.length > 0) {
          resetTranslation();
        }
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "t") {
        e.preventDefault();
        if (translatedBlocks.length > 0) setShowTranslated((v) => !v);
        else runTranslateRegion();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "t") {
        e.preventDefault();
        runOcrExtract();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        exportRegion(true, false);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "p") {
        e.preventDefault();
        exportRegion(false, true);
        return;
      }
      if (!e.ctrlKey && !e.metaKey) {
        const k = e.key.toLowerCase();
        if (k === "c" && cursorInfo) {
          invoke("paste_custom_text", { text: cursorInfo.hex, copyOnly: true });
          showToast(`已复制颜色 ${cursorInfo.hex}`);
        } else if (k === "r") setTool("rect");
        else if (k === "o") setTool("ellipse");
        else if (k === "a") setTool("arrow");
        else if (k === "p") setTool("pen");
        else if (k === "h") setTool("highlighter");
        else if (k === "m") setTool("mosaic");
        else if (k === "t") setTool("text");
        else if (k === "n") setTool("number");
        else if (k === "v") setTool("select");
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.key === " ") setPeekingOriginal(false);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
    };
  }, [selection, annotations, imgEl, cursorInfo, translatedBlocks, showTranslated, transPhase, targetLang]);

  const handleMouseDown = (e: React.MouseEvent) => {
    if (e.button === 2) {
      if (selection) {
        setSelection(null);
        setAnnotations([]);
        resetTranslation();
        setTool("select");
      } else {
        invoke("close_screenshot");
      }
      return;
    }
    const pt = { x: e.clientX, y: e.clientY };

    // Curtain handle hit test
    if (selection && translatedBlocks.length > 0 && showTranslated && curtainMode) {
      const splitX = selection.x + selection.w * curtainRatio;
      if (Math.abs(pt.x - splitX) <= 18 && pt.y >= selection.y && pt.y <= selection.y + selection.h) {
        setDraggingCurtain(true);
        return;
      }
    }

    // Resize or move existing selection when in select tool
    if (selection && tool === "select") {
      const hit = hitTestSelectionHandle(pt, selection);
      if (hit !== "none") {
        setDragMode(hit);
        setDragOrigin(pt);
        setDragStartSel({ ...selection });
        return;
      }
    }

    // Start new selection (or click on hovered window)
    if (!selection || tool === "select") {
      setDragMode("new");
      setDragOrigin(pt);
      setDragStartSel(null);
      setAnnotations([]);
      resetTranslation();
      return;
    }

    if (tool === "number") {
      setAnnotations((prev) => [...prev, { tool: "number", color, size: strokeSize, points: [pt], number: numberSeq }]);
      setNumberSeq((n) => n + 1);
      return;
    }
    if (tool === "text") {
      const txt = window.prompt("输入标注文字：");
      if (txt) {
        setAnnotations((prev) => [...prev, { tool: "text", color, size: strokeSize, points: [pt], text: txt }]);
      }
      return;
    }
    setDraft({ tool, color, size: strokeSize, points: [pt] });
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    const pt = { x: e.clientX, y: e.clientY };

    if (draggingCurtain && selection && selection.w > 0) {
      const r = (pt.x - selection.x) / selection.w;
      setCurtainRatio(Math.max(0.02, Math.min(0.98, r)));
      return;
    }

    if (imgEl && hiddenCanvasRef.current) {
      const sx = Math.min(imgEl.naturalWidth - 1, Math.max(0, Math.round((pt.x / window.innerWidth) * imgEl.naturalWidth)));
      const sy = Math.min(imgEl.naturalHeight - 1, Math.max(0, Math.round((pt.y / window.innerHeight) * imgEl.naturalHeight)));
      const d = hiddenCanvasRef.current.getContext("2d")?.getImageData(sx, sy, 1, 1).data;
      if (d) {
        const hex = `#${[d[0], d[1], d[2]].map((v) => v.toString(16).padStart(2, "0")).join("").toUpperCase()}`;
        setCursorInfo({ x: pt.x, y: pt.y, hex, rgb: `${d[0]}, ${d[1]}, ${d[2]}` });
      }
    }

    // Active drag (new / move / 8-handle resize)
    if (dragMode !== "none" && dragOrigin) {
      if (dragMode === "new") {
        const dx = Math.abs(pt.x - dragOrigin.x);
        const dy = Math.abs(pt.y - dragOrigin.y);
        if (dx > 3 || dy > 3) {
          setHoveredWin(null);
          setSelection({
            x: Math.min(dragOrigin.x, pt.x),
            y: Math.min(dragOrigin.y, pt.y),
            w: dx,
            h: dy,
          });
        }
        return;
      }
      if (dragStartSel) {
        const dx = pt.x - dragOrigin.x;
        const dy = pt.y - dragOrigin.y;
        let { x, y, w, h } = dragStartSel;
        if (dragMode === "move") {
          x = Math.max(0, Math.min(window.innerWidth - w, x + dx));
          y = Math.max(0, Math.min(window.innerHeight - h, y + dy));
        } else {
          if (dragMode.includes("w")) {
            const nx = Math.min(x + w - 8, Math.max(0, x + dx));
            w = x + w - nx;
            x = nx;
          }
          if (dragMode.includes("e")) {
            w = Math.max(8, Math.min(window.innerWidth - x, w + dx));
          }
          if (dragMode.includes("n")) {
            const ny = Math.min(y + h - 8, Math.max(0, y + dy));
            h = y + h - ny;
            y = ny;
          }
          if (dragMode.includes("s")) {
            h = Math.max(8, Math.min(window.innerHeight - y, h + dy));
          }
        }
        setSelection({ x, y, w, h });
        return;
      }
    }

    if (draft) {
      setDraft((prev) => (prev ? { ...prev, points: [...prev.points, pt] } : null));
      return;
    }

    // Hover handle cursor when selection exists
    if (selection && tool === "select") {
      setHoverHandle(hitTestSelectionHandle(pt, selection));
    } else if (hoverHandle !== "none") {
      setHoverHandle("none");
    }

    // Snipaste-style automatic window detection before selection
    if (!selection && imgEl && detectedWindows.length > 0) {
      const scaleX = imgEl.naturalWidth / window.innerWidth;
      const scaleY = imgEl.naturalHeight / window.innerHeight;
      const px = pt.x * scaleX;
      const py = pt.y * scaleY;
      const found = detectedWindows.find(
        (w) => px >= w.x && px <= w.x + w.width && py >= w.y && py <= w.y + w.height
      );
      if (found) {
        const rx = Math.max(0, found.x / scaleX);
        const ry = Math.max(0, found.y / scaleY);
        const rw = Math.min(window.innerWidth - rx, (found.x + found.width) / scaleX - rx);
        const rh = Math.min(window.innerHeight - ry, (found.y + found.height) / scaleY - ry);
        setHoveredWin({ x: rx, y: ry, w: rw, h: rh, title: found.title });
      } else {
        setHoveredWin(null);
      }
    }

    // Hover original text tooltip on translated blocks
    if (selection && imgEl && translatedBlocks.length > 0 && showTranslated && !peekingOriginal) {
      const scaleX = imgEl.naturalWidth / window.innerWidth;
      const scaleY = imgEl.naturalHeight / window.innerHeight;
      const hit = translatedBlocks.find((b) => {
        const bx = selection.x + b.x / scaleX;
        const by = selection.y + b.y / scaleY;
        const bw = b.width / scaleX;
        const bh = b.height / scaleY;
        return pt.x >= bx - 4 && pt.x <= bx + bw + 4 && pt.y >= by - 4 && pt.y <= by + bh + 4;
      });
      setHoveredBlock(hit || null);
    } else if (hoveredBlock) {
      setHoveredBlock(null);
    }
  };

  const handleMouseUp = (e: React.MouseEvent) => {
    if (draggingCurtain) {
      setDraggingCurtain(false);
      return;
    }
    if (dragMode === "new" && dragOrigin) {
      const dx = Math.abs(e.clientX - dragOrigin.x);
      const dy = Math.abs(e.clientY - dragOrigin.y);
      // Single click without drag -> Snipaste-style instant window selection!
      if (dx <= 3 && dy <= 3 && hoveredWin) {
        setSelection({ x: hoveredWin.x, y: hoveredWin.y, w: hoveredWin.w, h: hoveredWin.h });
        setHoveredWin(null);
      }
      setDragMode("none");
      setDragOrigin(null);
      return;
    }
    if (dragMode !== "none") {
      setDragMode("none");
      setDragOrigin(null);
      setDragStartSel(null);
      return;
    }
    if (draft) {
      setAnnotations((prev) => [...prev, draft]);
      setDraft(null);
    }
  };

  const handleDoubleClick = (e: React.MouseEvent) => {
    if (selection && tool === "select") {
      const pt = { x: e.clientX, y: e.clientY };
      if (pt.x >= selection.x && pt.x <= selection.x + selection.w && pt.y >= selection.y && pt.y <= selection.y + selection.h) {
        exportRegion(false, false);
      }
    }
  };

  const showTransBar = transPhase !== "idle";
  const toolbarWidth = 680;
  const toolbarTop = selection
    ? Math.min(window.innerHeight - (showTransBar ? 104 : 56), selection.y + selection.h + 10)
    : 0;
  const toolbarLeft = selection
    ? Math.max(12, Math.min(window.innerWidth - toolbarWidth - 12, selection.x + selection.w - toolbarWidth))
    : 0;

  const showMagnifier = cursorInfo && (!selection || dragMode !== "none");
  const activeCursor = draggingCurtain
    ? "ew-resize"
    : dragMode !== "none"
    ? cursorForMode(dragMode)
    : selection && tool === "select"
    ? cursorForMode(hoverHandle)
    : "crosshair";

  const activeDimRect = selection && selection.w >= 2 && selection.h >= 2 ? selection : hoveredWin;

  return (
    <div
      style={{ width: "100%", height: "100%", position: "relative", cursor: activeCursor }}
      onContextMenu={(e) => e.preventDefault()}
    >
      <canvas
        ref={canvasRef}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onDoubleClick={handleDoubleClick}
        style={{ display: "block", width: "100%", height: "100%" }}
      />

      {/* Snipaste-style 15x15 Live Pixel Magnifier */}
      {showMagnifier && cursorInfo && (
        <div
          style={{
            position: "fixed",
            left: cursorInfo.x + 170 > window.innerWidth ? cursorInfo.x - 150 : cursorInfo.x + 20,
            top: cursorInfo.y + 185 > window.innerHeight ? cursorInfo.y - 175 : cursorInfo.y + 20,
            width: 128,
            borderRadius: 8,
            overflow: "hidden",
            background: "rgba(17, 19, 27, 0.92)",
            border: "1px solid rgba(255,255,255,0.22)",
            boxShadow: "0 10px 26px rgba(0,0,0,0.45)",
            pointerEvents: "none",
          }}
        >
          <canvas ref={magnifierRef} style={{ display: "block", width: 126, height: 120 }} />
          <div
            style={{
              padding: "4px 6px",
              fontSize: 10,
              fontFamily: "var(--font-mono)",
              color: "#e5e7eb",
              lineHeight: 1.45,
            }}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 5 }}>
              <span style={{ width: 9, height: 9, borderRadius: 2, background: cursorInfo.hex, border: "1px solid #fff" }} />
              <span>{cursorInfo.hex}</span>
            </div>
            <div style={{ color: "#9ca3af" }}>按 C 复制颜色</div>
          </div>
        </div>
      )}

      {/* Curtain Handle & Labels */}
      {selection && translatedBlocks.length > 0 && showTranslated && curtainMode && !peekingOriginal && (
        <>
          <div
            onMouseDown={(e) => {
              e.stopPropagation();
              setDraggingCurtain(true);
            }}
            style={{
              position: "fixed",
              left: selection.x + selection.w * curtainRatio - 14,
              top: selection.y + selection.h / 2 - 14,
              width: 28,
              height: 28,
              borderRadius: 999,
              background: "#ffffff",
              color: "#111827",
              boxShadow: "0 3px 12px rgba(0,0,0,0.45)",
              display: "flex",
              alignItems: "center",
              justifyContent: "center",
              fontSize: 13,
              fontWeight: 700,
              cursor: "ew-resize",
              userSelect: "none",
            }}
          >
            ‹ ›
          </div>
          <div
            style={{
              position: "fixed",
              left: selection.x + 8,
              top: selection.y + 8,
              padding: "2px 7px",
              borderRadius: 5,
              background: "rgba(0,0,0,0.68)",
              color: "#fff",
              fontSize: 10.5,
              pointerEvents: "none",
            }}
          >
            原文
          </div>
          <div
            style={{
              position: "fixed",
              left: selection.x + selection.w - 42,
              top: selection.y + 8,
              padding: "2px 7px",
              borderRadius: 5,
              background: "rgba(59,130,246,0.88)",
              color: "#fff",
              fontSize: 10.5,
              pointerEvents: "none",
            }}
          >
            译文
          </div>
        </>
      )}

      {/* Hover Original Text Tooltip */}
      {hoveredBlock && selection && imgEl && (
        <div
          style={{
            position: "fixed",
            left: Math.max(12, Math.min(window.innerWidth - 340, selection.x + hoveredBlock.x / (imgEl.naturalWidth / window.innerWidth))),
            top: Math.max(12, selection.y + hoveredBlock.y / (imgEl.naturalHeight / window.innerHeight) - 36),
            maxWidth: 320,
            padding: "5px 9px",
            borderRadius: 7,
            background: "rgba(17, 19, 27, 0.92)",
            border: "1px solid rgba(255,255,255,0.16)",
            color: "#e5e7eb",
            fontSize: 11.5,
            lineHeight: 1.4,
            pointerEvents: "none",
            boxShadow: "0 8px 20px rgba(0,0,0,0.4)",
          }}
        >
          <span style={{ color: "#9ca3af", marginRight: 5 }}>原文:</span>
          {hoveredBlock.original}
        </div>
      )}

      {toast && (
        <div
          style={{
            position: "fixed",
            top: 24,
            left: "50%",
            transform: "translateX(-50%)",
            padding: "7px 16px",
            borderRadius: 999,
            background: "rgba(17, 24, 39, 0.92)",
            border: "1px solid rgba(59,130,246,0.5)",
            color: "#fff",
            fontSize: 12.5,
            fontWeight: 600,
            boxShadow: "0 8px 24px rgba(0,0,0,0.4)",
          }}
        >
          {toast}
        </div>
      )}

      {/* Selection or Hovered Window Dimensions Badge */}
      {activeDimRect && activeDimRect.w > 4 && activeDimRect.h > 4 && (
        <div
          style={{
            position: "fixed",
            left: activeDimRect.x,
            top: Math.max(8, activeDimRect.y - 26),
            padding: "2px 8px",
            borderRadius: 6,
            background: "rgba(18, 19, 26, 0.86)",
            color: "#fff",
            fontSize: 11,
            fontFamily: "var(--font-mono)",
            pointerEvents: "none",
            maxWidth: 360,
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
        >
          {Math.round(activeDimRect.w * (window.devicePixelRatio || 1))} ×{" "}
          {Math.round(activeDimRect.h * (window.devicePixelRatio || 1))}
          {!selection && hoveredWin?.title ? ` · ${hoveredWin.title}` : ""}
        </div>
      )}

      {/* Floating Annotation & OCR / Translation Toolbar */}
      {selection && dragMode === "none" && selection.w > 12 && selection.h > 12 && (
        <div
          style={{
            position: "fixed",
            top: toolbarTop,
            left: toolbarLeft,
            display: "flex",
            flexDirection: "column",
            alignItems: "flex-end",
            gap: 6,
          }}
          onMouseDown={(e) => e.stopPropagation()}
        >
          <div
            style={{
              padding: "6px 10px",
              borderRadius: 12,
              background: "rgba(22, 24, 33, 0.94)",
              border: "1px solid rgba(255,255,255,0.14)",
              boxShadow: "0 12px 30px rgba(0,0,0,0.45)",
              display: "flex",
              alignItems: "center",
              gap: 3,
              color: "#f3f4f6",
            }}
          >
            {(
              [
                ["rect", <Square size={15} />, "矩形 (R)"],
                ["ellipse", <Circle size={15} />, "椭圆 (O)"],
                ["arrow", <ArrowUpRight size={15} />, "箭头 (A)"],
                ["pen", <Pencil size={15} />, "画笔 (P)"],
                ["highlighter", <Highlighter size={15} />, "荧光笔 (H)"],
                ["mosaic", <Grid3x3 size={15} />, "马赛克 (M)"],
                ["text", <Type size={15} />, "文字 (T)"],
                ["number", <Hash size={15} />, "序号 (N)"],
              ] as const
            ).map(([id, icon, title]) => (
              <button
                key={id}
                title={title}
                className={`icon-btn ${tool === id ? "active" : ""}`}
                style={{ width: 29, height: 29, color: tool === id ? "#60a5fa" : "#e5e7eb" }}
                onClick={() => setTool((cur) => (cur === id ? "select" : id))}
              >
                {icon}
              </button>
            ))}

            <div style={{ width: 1, height: 18, background: "rgba(255,255,255,0.16)", margin: "0 4px" }} />

            {COLORS.map((c) => (
              <button
                key={c}
                onClick={() => setColor(c)}
                style={{
                  width: 15,
                  height: 15,
                  borderRadius: 999,
                  background: c,
                  border: color === c ? "2px solid #3b82f6" : "1px solid rgba(255,255,255,0.35)",
                  cursor: "pointer",
                  padding: 0,
                }}
              />
            ))}

            <div style={{ width: 1, height: 18, background: "rgba(255,255,255,0.16)", margin: "0 4px" }} />

            <button
              title="提取图中文字 (Ctrl+T)"
              data-testid="screenshot-ocr-btn"
              className="icon-btn"
              style={{ width: 30, height: 29, color: "#e5e7eb" }}
              disabled={ocrBusy}
              onClick={runOcrExtract}
            >
              {ocrBusy ? <Loader2 size={15} className="spin" /> : <ScanText size={15} />}
            </button>

            <button
              title="识别并原位翻译选中区域 (Ctrl+Shift+T)"
              data-testid="screenshot-translate-btn"
              className={`icon-btn ${translatedBlocks.length > 0 && showTranslated ? "active" : ""}`}
              style={{
                width: 30,
                height: 29,
                color: translatedBlocks.length > 0 && showTranslated ? "#60a5fa" : "#e5e7eb",
              }}
              disabled={transPhase === "ocr" || transPhase === "translating"}
              onClick={() => {
                if (translatedBlocks.length > 0) setShowTranslated((v) => !v);
                else runTranslateRegion();
              }}
            >
              {transPhase === "ocr" || transPhase === "translating" ? (
                <Loader2 size={15} className="spin" />
              ) : (
                <Languages size={15} />
              )}
            </button>

            <div style={{ width: 1, height: 18, background: "rgba(255,255,255,0.16)", margin: "0 4px" }} />

            <button
              title="撤销 (Ctrl+Z)"
              className="icon-btn"
              style={{ width: 29, height: 29, color: "#e5e7eb" }}
              onClick={() => {
                if (annotations.length > 0) setAnnotations((prev) => prev.slice(0, -1));
                else if (translatedBlocks.length > 0) resetTranslation();
              }}
            >
              <Undo2 size={15} />
            </button>
            <button
              title="贴到屏幕 (Ctrl+P)"
              className="icon-btn"
              style={{ width: 29, height: 29, color: "#e5e7eb" }}
              onClick={() => exportRegion(false, true)}
            >
              <Pin size={15} />
            </button>
            <button
              title="保存为 PNG (Ctrl+S)"
              className="icon-btn"
              style={{ width: 29, height: 29, color: "#e5e7eb" }}
              onClick={() => exportRegion(true, false)}
            >
              <Download size={15} />
            </button>
            <button
              title="取消 (Esc)"
              className="icon-btn"
              style={{ width: 29, height: 29, color: "#fca5a5" }}
              onClick={() => invoke("close_screenshot")}
            >
              <X size={15} />
            </button>
            <button
              className="pill-btn primary"
              style={{ height: 29, padding: "0 12px" }}
              onClick={() => exportRegion(false, false)}
            >
              <Check size={14} /> 完成
            </button>
          </div>

          {/* Translation Control Bar */}
          {showTransBar && (
            <div
              style={{
                padding: "6px 12px",
                borderRadius: 11,
                background: "rgba(22, 24, 33, 0.94)",
                border: "1px solid rgba(255,255,255,0.14)",
                boxShadow: "0 10px 24px rgba(0,0,0,0.42)",
                display: "flex",
                alignItems: "center",
                gap: 8,
                fontSize: 12,
                color: "#f3f4f6",
              }}
            >
              {transPhase === "ocr" && (
                <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                  <Loader2 size={13} className="spin" /> 正在本机识别图中文字…
                </span>
              )}
              {transPhase === "translating" && (
                <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                  <Loader2 size={13} className="spin" /> 正在翻译 {cachedOcrBlocks.length} 处文字…
                </span>
              )}
              {transPhase === "error" && (
                <>
                  <span style={{ color: "#fca5a5", maxWidth: 360, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                    {transError}
                  </span>
                  <button
                    className="pill-btn primary"
                    style={{ padding: "3px 9px", fontSize: 11 }}
                    onClick={() => {
                      invoke("close_screenshot");
                      invoke("open_settings", { tab: "translation" });
                    }}
                  >
                    <Settings size={11} /> 去设置
                  </button>
                  <button
                    className="pill-btn secondary"
                    style={{ padding: "3px 9px", fontSize: 11 }}
                    onClick={() => runTranslateRegion(targetLang, cachedOcrBlocks)}
                  >
                    重试
                  </button>
                </>
              )}
              {transPhase === "done" && (
                <>
                  <select
                    className="settings-input"
                    style={{ padding: "3px 8px", fontSize: 11.5, background: "rgba(255,255,255,0.1)", color: "#fff" }}
                    value={targetLang}
                    onChange={(e) => {
                      const next = e.target.value;
                      setTargetLang(next);
                      runTranslateRegion(next, cachedOcrBlocks);
                    }}
                  >
                    {TARGET_LANGS.map((l) => (
                      <option key={l.code} value={l.code} style={{ color: "#111827" }}>
                        → {l.label}
                      </option>
                    ))}
                  </select>

                  <div style={{ display: "flex", background: "rgba(255,255,255,0.08)", borderRadius: 7, padding: 2 }}>
                    <button
                      className={`pill-btn ${!showTranslated ? "primary" : ""}`}
                      style={{
                        padding: "2px 8px",
                        fontSize: 11,
                        background: !showTranslated ? "var(--accent)" : "transparent",
                        color: "#fff",
                      }}
                      onClick={() => setShowTranslated(false)}
                    >
                      原文
                    </button>
                    <button
                      className={`pill-btn ${showTranslated ? "primary" : ""}`}
                      style={{
                        padding: "2px 8px",
                        fontSize: 11,
                        background: showTranslated ? "var(--accent)" : "transparent",
                        color: "#fff",
                      }}
                      onClick={() => setShowTranslated(true)}
                    >
                      译文
                    </button>
                  </div>

                  <button
                    className={`pill-btn ${curtainMode ? "primary" : "secondary"}`}
                    style={{ padding: "3px 9px", fontSize: 11 }}
                    onClick={() => {
                      setShowTranslated(true);
                      setCurtainMode((v) => !v);
                    }}
                  >
                    <Columns2 size={12} /> 卷帘对比
                  </button>

                  <button
                    className="pill-btn secondary"
                    style={{ padding: "3px 9px", fontSize: 11 }}
                    onClick={async () => {
                      const txt = translatedBlocks.map((b) => b.translated).join("\n");
                      await invoke("paste_custom_text", { text: txt, copyOnly: true });
                      showToast("已复制全部译文");
                    }}
                  >
                    <Copy size={12} /> 复制译文
                  </button>

                  <span style={{ fontSize: 11, color: "rgba(255,255,255,0.55)" }}>
                    按住空格看原文
                  </span>
                </>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
};

import { AppLanguage, SensitiveKind } from "./types";

const zh = {
  searchPlaceholder: "搜索剪贴板…",
  searchImagesPlaceholder: "搜索图片…",
  all: "全部",
  text: "文本",
  link: "链接",
  code: "代码",
  image: "图片",
  file: "文件",
  color: "颜色",
  favorites: "收藏",
  today: "今天",
  yesterday: "昨天",
  earlier: "更早",
  itemsCount: (n: number) => `${n} 项`,
  imagesCount: (n: number) => `${n} 张图片`,
  pasteTo: (app: string) => `粘贴到「${app}」`,
  paste: "粘贴",
  pastePlain: "纯文本粘贴",
  copyOnly: "仅复制",
  preview: "预览",
  textPick: "拆词",
  translate: "翻译",
  favorite: "收藏",
  unfavorite: "取消收藏",
  delete: "删除",
  undo: "撤销",
  deletedUndo: "已删除条目",
  pinToScreen: "贴到屏幕",
  hangClothesline: "挂到晾衣绳",
  removeClothesline: "从绳上取下",
  openTarget: "打开",
  revealExplorer: "在资源管理器中显示",
  fileMissing: "文件已不存在",
  filesMissing: "文件均已不存在",
  recordingPaused: "记录已暂停",
  resume: "继续记录",
  tamperBanner: "检测到剪贴板地址被替换",
  viewDetails: "查看详情",
  emptyTitle: "剪贴板历史为空",
  emptyDesc: "复制文本、链接、代码、颜色、图片或文件后会自动出现在这里。",
  noResultsTitle: "没有匹配的条目",
  noResultsDesc: "多个关键词需要全部命中。试试减少关键词或切换分类。",
  searchFirstWord: (w: string) => `只搜「${w}」`,
  tamperedSource: "来源未知 · 替换了上一条",
  tamperedHint: "不会出现在 Ctrl+1–9 里，不能粘贴或复制",
  tamperedBlockedToast: "这一条替换了你复制的内容，Cubby 不会粘贴或复制它",
  guardingBadge: "守护中",
  verifiedBadge: "校验通过",
  helpTitle: "键盘快捷键",
  helpClose: "按 Esc 关闭",
  previewTitle: "预览",
  textPickTitle: "拆词",
  textPickSubtitle: (n: number) => `${n} 个词 · 点选或拖动选取`,
  textPickSelectAll: "全选",
  textPickClear: "清空",
  textPickSelected: (w: number, c: number) => `已选 ${w} 个词 · ${c} 个字符`,
  textPickUnsupported: "这个条目没有可拆分的文字",
  translateTitle: "翻译",
  translateTabTranslated: "译文",
  translateTabBilingual: "对照",
  translateTabOriginal: "原文",
  translateTranslating: "正在翻译…",
  translateSaveNew: "存为新条目",
  translatePaste: "粘贴译文",
  translateCopy: "复制译文",
  translateUnsupported: "仅文本条目支持翻译",
  translateGoSettings: "配置翻译引擎",
  copiedToast: "已复制到剪贴板",
  savedNewToast: "已存为新条目",
  layoutTooltip: "切换布局（浮动 / 右侧 / 底部）",
  screenshotTooltip: "截图与标注",
  clotheslineTooltip: "晾衣绳",
  settingsTooltip: "设置",
};

const en: typeof zh = {
  searchPlaceholder: "Search clipboard…",
  searchImagesPlaceholder: "Search images…",
  all: "All",
  text: "Text",
  link: "Links",
  code: "Code",
  image: "Images",
  file: "Files",
  color: "Colors",
  favorites: "Saved",
  today: "Today",
  yesterday: "Yesterday",
  earlier: "Earlier",
  itemsCount: (n: number) => `${n} items`,
  imagesCount: (n: number) => `${n} images`,
  pasteTo: (app: string) => `Paste to ${app}`,
  paste: "Paste",
  pastePlain: "Paste Plain",
  copyOnly: "Copy Only",
  preview: "Preview",
  textPick: "Pick Words",
  translate: "Translate",
  favorite: "Favorite",
  unfavorite: "Unfavorite",
  delete: "Delete",
  undo: "Undo",
  deletedUndo: "Item deleted",
  pinToScreen: "Pin to Screen",
  hangClothesline: "Hang on Clothesline",
  removeClothesline: "Remove from Clothesline",
  openTarget: "Open",
  revealExplorer: "Show in Explorer",
  fileMissing: "File no longer exists",
  filesMissing: "Files no longer exist",
  recordingPaused: "Recording paused",
  resume: "Resume",
  tamperBanner: "Clipboard address replacement detected",
  viewDetails: "Details",
  emptyTitle: "Clipboard history is empty",
  emptyDesc: "Copy text, links, code, colors, images, or files and they will appear here.",
  noResultsTitle: "No matching clips",
  noResultsDesc: "All keywords must match. Try fewer words or another category.",
  searchFirstWord: (w: string) => `Search "${w}" only`,
  tamperedSource: "Unknown source · Replaced previous item",
  tamperedHint: "Skipped by Ctrl+1–9; cannot be pasted or copied",
  tamperedBlockedToast: "This item replaced your copied address and cannot be pasted or copied.",
  guardingBadge: "Guarding",
  verifiedBadge: "Verified",
  helpTitle: "Keyboard Shortcuts",
  helpClose: "Press Esc to close",
  previewTitle: "Preview",
  textPickTitle: "Pick Words",
  textPickSubtitle: (n: number) => `${n} tokens · Click or drag to select`,
  textPickSelectAll: "Select All",
  textPickClear: "Clear",
  textPickSelected: (w: number, c: number) => `${w} selected · ${c} chars`,
  textPickUnsupported: "This item has no text to split",
  translateTitle: "Translate",
  translateTabTranslated: "Translated",
  translateTabBilingual: "Side by side",
  translateTabOriginal: "Original",
  translateTranslating: "Translating…",
  translateSaveNew: "Save as New",
  translatePaste: "Paste Translation",
  translateCopy: "Copy Translation",
  translateUnsupported: "Only text items can be translated",
  translateGoSettings: "Configure LLM Engine",
  copiedToast: "Copied to clipboard",
  savedNewToast: "Saved as new clip",
  layoutTooltip: "Cycle layout (Floating / Right / Bottom)",
  screenshotTooltip: "Screenshot & Annotate",
  clotheslineTooltip: "Clothesline",
  settingsTooltip: "Settings",
};

export function t(lang: AppLanguage) {
  return lang === "en" ? en : zh;
}

export function sensitiveKindLabel(kind: SensitiveKind, lang: AppLanguage): string {
  const isEn = lang === "en";
  switch (kind) {
    case "ethereum":
      return isEn ? "Ethereum Address" : "以太坊地址";
    case "bitcoin":
      return isEn ? "Bitcoin Address" : "比特币地址";
    case "tron":
      return isEn ? "TRON Address" : "波场 TRON 地址";
    case "solana":
      return isEn ? "Solana Address" : "Solana 地址";
    case "litecoin":
      return isEn ? "Litecoin Address" : "莱特币地址";
    case "bankCard":
      return isEn ? "Bank Card Number" : "银行卡号";
  }
}

export function formatRelativeTime(iso: string, lang: AppLanguage): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - new Date(iso).getTime()) / 1000));
  if (diffSec < 15) return lang === "en" ? "just now" : "刚刚";
  if (diffSec < 60) return lang === "en" ? `${diffSec}s ago` : `${diffSec} 秒前`;
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return lang === "en" ? `${mins}m ago` : `${mins} 分钟前`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return lang === "en" ? `${hrs}h ago` : `${hrs} 小时前`;
  const days = Math.floor(hrs / 24);
  if (days === 1) return lang === "en" ? "Yesterday" : "昨天";
  if (days < 7) return lang === "en" ? `${days}d ago` : `${days} 天前`;
  return new Date(iso).toLocaleDateString();
}

export function dayGroupKey(iso: string): "today" | "yesterday" | "earlier" {
  const d = new Date(iso);
  const now = new Date();
  const startToday = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const startYest = startToday - 86400_000;
  const ts = d.getTime();
  if (ts >= startToday) return "today";
  if (ts >= startYest) return "yesterday";
  return "earlier";
}

export function groupAddressBy4(val: string): string[] {
  const clean = val.replace(/\s+/g, "");
  const groups: string[] = [];
  for (let i = 0; i < clean.length; i += 4) {
    groups.push(clean.slice(i, i + 4));
  }
  return groups;
}

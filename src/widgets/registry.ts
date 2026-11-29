import type {
  WidgetCategory,
  WidgetDefinition,
  WidgetInstance,
  WidgetSize,
} from "../types/nexora2";

const STORAGE_KEY = "nexora-2-widget-layout-v1";

export const WIDGET_REGISTRY: readonly WidgetDefinition[] = [
  // SYSTEM
  {
    id: "performance-overview",
    name: { en: "Performance Overview", fa: "نمای کلی عملکرد" },
    description: {
      en: "Color-coded CPU, RAM, and GPU bars in a single card.",
      fa: "نوارهای رنگی مصرف CPU، RAM و GPU در یک کارت یکپارچه.",
    },
    category: "system",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "lg",
    defaultRefreshMs: 2000,
  },
  {
    id: "cpu-monitor",
    name: { en: "CPU Monitor", fa: "مانیتور پردازنده (CPU)" },
    description: {
      en: "Real-time processor utilization percentage.",
      fa: "نمایش زنده درصد مصرف پردازنده.",
    },
    category: "system",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "sm",
    defaultRefreshMs: 2000,
  },
  {
    id: "ram-monitor",
    name: { en: "RAM Monitor", fa: "مانیتور حافظه (RAM)" },
    description: {
      en: "Real-time system memory consumption.",
      fa: "نمایش زنده مصرف حافظه رم سیستم.",
    },
    category: "system",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "sm",
    defaultRefreshMs: 2000,
  },
  {
    id: "gpu-monitor",
    name: { en: "GPU Monitor", fa: "مانیتور کارت گرافیک (GPU)" },
    description: {
      en: "NVIDIA GPU utilization and temperature via NVML.",
      fa: "درصد مصرف و دمای کارت گرافیک انویدیا.",
    },
    category: "system",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "sm",
    defaultRefreshMs: 2000,
    requiresCapability: "gpu",
  },
  {
    id: "gpu-memory",
    name: { en: "GPU Memory (VRAM)", fa: "حافظه گرافیک (VRAM)" },
    description: {
      en: "Used and total GPU video memory.",
      fa: "میزان حافظه VRAM مصرفی و کل کارت گرافیک.",
    },
    category: "system",
    version: "2.0.0",
    supportedModes: ["expanded"],
    defaultSize: "sm",
    defaultRefreshMs: 3000,
    requiresCapability: "gpu",
  },
  {
    id: "network-monitor",
    name: { en: "Network Monitor", fa: "مانیتور شبکه" },
    description: {
      en: "Live upload and download throughput.",
      fa: "سرعت زنده آپلود و دانلود شبکه.",
    },
    category: "system",
    version: "2.0.0",
    supportedModes: ["expanded"],
    defaultSize: "md",
    defaultRefreshMs: 2000,
  },
  {
    id: "battery-status",
    name: { en: "Battery Status", fa: "وضعیت باتری" },
    description: {
      en: "Battery charge level and AC status on laptops.",
      fa: "درصد شارژ و وضعیت اتصال برق در لپ‌تاپ‌ها.",
    },
    category: "system",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "sm",
    defaultRefreshMs: 5000,
    requiresCapability: "battery",
  },

  // MEDIA
  {
    id: "media-now-playing",
    name: { en: "Now Playing", fa: "در حال پخش" },
    description: {
      en: "Active Windows / Spotify / browser media controls & artwork.",
      fa: "کنترل پخش و کاور آلبوم از اسپاتیفای، مرورگر و ویندوز.",
    },
    category: "media",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "lg",
    defaultRefreshMs: 2000,
    requiresCapability: "media",
  },

  // PRODUCTIVITY
  {
    id: "clock",
    name: { en: "Clock & Calendar", fa: "ساعت و تقویم" },
    description: {
      en: "Live clock with Gregorian and Jalali dates.",
      fa: "ساعت زنده همراه با تاریخ میلادی و شمسی.",
    },
    category: "productivity",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "md",
    defaultRefreshMs: 1000,
  },
  {
    id: "quick-notes",
    name: { en: "Quick Notes", fa: "یادداشت سریع" },
    description: {
      en: "Lightweight persistent scratchpad right inside the Workspace.",
      fa: "یادداشت‌برداری سریع و ماندگار داخل فضای کاری.",
    },
    category: "productivity",
    version: "2.0.0",
    supportedModes: ["expanded"],
    defaultSize: "lg",
    defaultRefreshMs: 0,
  },
  {
    id: "timer",
    name: { en: "Focus Timer", fa: "تایمر تمرکز" },
    description: {
      en: "25-minute Pomodoro / custom countdown timer.",
      fa: "تایمر شمارش معکوس ۲۵ دقیقه‌ای پومودورو.",
    },
    category: "productivity",
    version: "2.0.0",
    supportedModes: ["expanded"],
    defaultSize: "md",
    defaultRefreshMs: 1000,
  },

  // ENGINES & CONTROLS
  {
    id: "live-subtitles",
    name: { en: "Live Subtitles Engine", fa: "موتور زیرنویس زنده" },
    description: {
      en: "Start/stop real-time offline or online subtitle translation.",
      fa: "شروع و توقف زیرنویس و ترجمه زنده آفلاین یا آنلاین.",
    },
    category: "engines",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "sm",
    defaultRefreshMs: 0,
    requiresCapability: "subtitles",
  },
  {
    id: "live-dubbing",
    name: { en: "Live Dubbing Engine", fa: "موتور دوبله زنده" },
    description: {
      en: "Start/stop Nexora-Voice offline Persian live dubbing.",
      fa: "شروع و توقف دوبله زنده فارسی Nexora-Voice.",
    },
    category: "engines",
    version: "2.0.0",
    supportedModes: ["compact", "expanded"],
    defaultSize: "sm",
    defaultRefreshMs: 0,
    requiresCapability: "dubbing",
  },
];

export const DEFAULT_WIDGET_INSTANCES: readonly WidgetInstance[] = [
  {
    widgetId: "performance-overview",
    enabled: true,
    size: "lg",
    order: 0,
    showInCompact: true,
    showInExpanded: true,
  },
  {
    widgetId: "media-now-playing",
    enabled: true,
    size: "lg",
    order: 1,
    showInCompact: true,
    showInExpanded: true,
  },
  {
    widgetId: "network-monitor",
    enabled: true,
    size: "sm",
    order: 2,
    showInCompact: false,
    showInExpanded: true,
  },
  {
    widgetId: "timer",
    enabled: true,
    size: "sm",
    order: 3,
    showInCompact: false,
    showInExpanded: true,
  },
  {
    widgetId: "live-subtitles",
    enabled: true,
    size: "sm",
    order: 4,
    showInCompact: true,
    showInExpanded: true,
  },
  {
    widgetId: "live-dubbing",
    enabled: true,
    size: "sm",
    order: 5,
    showInCompact: true,
    showInExpanded: true,
  },
  {
    widgetId: "quick-notes",
    enabled: true,
    size: "lg",
    order: 6,
    showInCompact: false,
    showInExpanded: true,
  },
  {
    widgetId: "clock",
    enabled: false,
    size: "md",
    order: 7,
    showInCompact: true,
    showInExpanded: false,
  },
  {
    widgetId: "gpu-memory",
    enabled: false,
    size: "sm",
    order: 8,
    showInCompact: false,
    showInExpanded: true,
  },
  {
    widgetId: "battery-status",
    enabled: false,
    size: "sm",
    order: 9,
    showInCompact: false,
    showInExpanded: true,
  },
];

export function widgetById(id: string): WidgetDefinition | undefined {
  return WIDGET_REGISTRY.find((w) => w.id === id);
}

export function widgetsByCategory(
  category: WidgetCategory,
): readonly WidgetDefinition[] {
  return WIDGET_REGISTRY.filter((w) => w.category === category);
}

export function loadWidgetLayout(): WidgetInstance[] {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_WIDGET_INSTANCES.map((w) => ({ ...w }));
    const parsed = JSON.parse(raw) as WidgetInstance[];
    if (!Array.isArray(parsed) || parsed.length === 0) {
      return DEFAULT_WIDGET_INSTANCES.map((w) => ({ ...w }));
    }
    const valid = parsed.filter(
      (item) => item && typeof item.widgetId === "string" && widgetById(item.widgetId),
    );
    // Append any newly registered default widgets missing from older saved layouts
    const seen = new Set(valid.map((w) => w.widgetId));
    for (const def of DEFAULT_WIDGET_INSTANCES) {
      if (!seen.has(def.widgetId)) {
        valid.push({ ...def, order: valid.length });
      }
    }
    return valid
      .sort((a, b) => a.order - b.order)
      .map((w, i) => ({ ...w, order: i }));
  } catch {
    return DEFAULT_WIDGET_INSTANCES.map((w) => ({ ...w }));
  }
}

export function saveWidgetLayout(items: WidgetInstance[]): void {
  try {
    const normalized = items.map((w, i) => ({ ...w, order: i }));
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(normalized));
  } catch {
    // Ignore storage quota errors
  }
}

export function resetWidgetLayout(): WidgetInstance[] {
  const fresh = DEFAULT_WIDGET_INSTANCES.map((w) => ({ ...w }));
  saveWidgetLayout(fresh);
  return fresh;
}

export function reorderWidgets(
  items: WidgetInstance[],
  fromId: string,
  toId: string,
): WidgetInstance[] {
  if (fromId === toId) return items;
  const list = [...items];
  const fromIdx = list.findIndex((w) => w.widgetId === fromId);
  const toIdx = list.findIndex((w) => w.widgetId === toId);
  if (fromIdx < 0 || toIdx < 0) return items;
  const [moved] = list.splice(fromIdx, 1);
  list.splice(toIdx, 0, moved);
  return list.map((w, i) => ({ ...w, order: i }));
}

export function cycleWidgetSize(size: WidgetSize): WidgetSize {
  return size === "sm" ? "md" : size === "md" ? "lg" : "sm";
}

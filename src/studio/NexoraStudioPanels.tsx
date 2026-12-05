import { memo, useState } from "react";
import type {
  AdaptiveRule,
  NexoraProfile,
  StudioSection,
  WidgetCategory,
  WidgetInstance,
} from "../types/nexora2";
import {
  NxBadge,
  NxButton,
  NxCard,
  NxMeter,
  NxSectionHeader,
  NxSwitch,
} from "../components/ui/NexoraUI";
import {
  WIDGET_REGISTRY,
  cycleWidgetSize,
  reorderWidgets,
  resetWidgetLayout,
  saveWidgetLayout,
  widgetById,
} from "../widgets/registry";
import {
  ISLAND_MODE_OPTIONS,
  type IslandModePreference,
} from "../components/island/IslandModeController";
import {
  applyProfileLayout,
  saveProfiles,
} from "./profilesStore";
import {
  resetAdaptiveRules,
  saveAdaptiveRules,
} from "../adaptive/rulesEngine";

export const STUDIO_NAV_ITEMS: readonly {
  id: StudioSection;
  label: { en: string; fa: string };
}[] = [
  { id: "dashboard", label: { en: "Dashboard", fa: "داشبورد" } },
  { id: "appearance", label: { en: "Appearance", fa: "ظاهر و تم" } },
  { id: "layout", label: { en: "Layout Editor", fa: "ویرایشگر چیدمان" } },
  { id: "widgets", label: { en: "Widget Library", fa: "کتابخانه ویجت‌ها" } },
  { id: "behavior", label: { en: "Behavior", fa: "رفتار هوشمند" } },
  { id: "integrations", label: { en: "Integrations", fa: "یکپارچه‌سازی و موتورها" } },
  { id: "profiles", label: { en: "Profiles", fa: "پروفایل‌ها" } },
  { id: "performance", label: { en: "Performance", fa: "عملکرد" } },
  { id: "updates", label: { en: "Updates", fa: "به‌روزرسانی" } },
  { id: "visualizer_lyrics", label: { en: "Visualizer & Lyrics", fa: "ویژوالایزر و لیریکس" } },
  { id: "extensions", label: { en: "Extensions", fa: "افزونه‌ها" } },
  { id: "about", label: { en: "About", fa: "درباره NEXORA" } },
];

export const StudioDashboardPanel = memo(function StudioDashboardPanel({
  language,
  activeProfile,
  themeName,
  islandMode,
  activeWidgetCount,
  appVersion,
  onNavigate,
}: {
  language: "en" | "fa";
  activeProfile: NexoraProfile | undefined;
  themeName: string;
  islandMode: string;
  activeWidgetCount: number;
  appVersion: string;
  onNavigate: (sec: StudioSection) => void;
}) {
  const fa = language === "fa";
  return (
    <div className="nx-studio-stack nx-anim-fade-up">
      <NxSectionHeader
        eyebrow="NEXORA STUDIO 2.0"
        title={fa ? "داشبورد مدیریت" : "Studio Dashboard"}
        description={
          fa
            ? "نمای کلی محیط کنترل دسکتاپ NEXORA، پروفایل فعال، ماژول‌ها و دسترسی سریع."
            : "Overview of your adaptive desktop control environment, active profile, and modules."
        }
        actions={<NxBadge tone="accent">v{appVersion}</NxBadge>}
      />

      <div className="nx-studio-kpi-grid">
        <NxCard
          interactive
          title={fa ? "پروفایل فعال" : "Active Profile"}
          badge={<NxBadge tone="success">{fa ? "فعال" : "Active"}</NxBadge>}
          onClick={() => onNavigate("profiles")}
          style={{ cursor: "pointer" }}
        >
          <div className="nx-studio-kpi-val">
            {activeProfile?.name ?? "Productivity"}
          </div>
          <div className="nx-card-subtitle">
            {activeProfile?.description ?? ""}
          </div>
        </NxCard>

        <NxCard
          interactive
          title={fa ? "حالت داینامیک آیلند" : "Dynamic Island Mode"}
          badge={<NxBadge tone="accent">{islandMode}</NxBadge>}
          onClick={() => onNavigate("behavior")}
          style={{ cursor: "pointer" }}
        >
          <div className="nx-studio-kpi-val">{themeName}</div>
          <div className="nx-card-subtitle">
            {fa ? "تم فعال فعلی" : "Current active theme"}
          </div>
        </NxCard>

        <NxCard
          interactive
          title={fa ? "ویجت‌های فعال" : "Active Widgets"}
          badge={<NxBadge>{activeWidgetCount} / {WIDGET_REGISTRY.length}</NxBadge>}
          onClick={() => onNavigate("widgets")}
          style={{ cursor: "pointer" }}
        >
          <div className="nx-studio-kpi-val">{activeWidgetCount}</div>
          <div className="nx-card-subtitle">
            {fa ? "ماژول‌های فعال در فضای کاری" : "Modules enabled in Workspace"}
          </div>
        </NxCard>
      </div>

      <NxCard
        title={fa ? "دسترسی سریع" : "Quick Studio Actions"}
        subtitle={
          fa
            ? "چیدمان آیلند را بدون کدنویسی تغییر دهید یا پروفایل‌ها را مدیریت کنید."
            : "Customize your Island visually without code, manage widgets, or check updates."
        }
      >
        <div className="nx-ws-actions-row">
          <NxButton variant="primary" onClick={() => onNavigate("layout")}>
            {fa ? "باز کردن ویرایشگر چیدمان" : "Open Layout Editor"}
          </NxButton>
          <NxButton variant="secondary" onClick={() => onNavigate("appearance")}>
            {fa ? "تنظیم ظاهر و تم" : "Customize Appearance"}
          </NxButton>
          <NxButton variant="secondary" onClick={() => onNavigate("integrations")}>
            {fa ? "موتورهای ترجمه و دوبله" : "Engines & Integrations"}
          </NxButton>
          <NxButton variant="ghost" onClick={() => onNavigate("updates")}>
            {fa ? "بررسی آپدیت" : "Check Updates"}
          </NxButton>
        </div>
      </NxCard>
    </div>
  );
});

export const StudioLayoutEditorPanel = memo(function StudioLayoutEditorPanel({
  language,
  widgets,
  onChangeWidgets,
}: {
  language: "en" | "fa";
  widgets: WidgetInstance[];
  onChangeWidgets: (next: WidgetInstance[]) => void;
}) {
  const fa = language === "fa";
  const [previewMode, setPreviewMode] = useState<"compact" | "expanded">("expanded");
  const [dragId, setDragId] = useState<string | null>(null);
  const [overId, setOverId] = useState<string | null>(null);

  const visibleInPreview = widgets.filter((w) =>
    previewMode === "compact" ? w.enabled && w.showInCompact : w.enabled && w.showInExpanded,
  );

  const updateOne = (id: string, patch: Partial<WidgetInstance>) => {
    const next = widgets.map((w) => (w.widgetId === id ? { ...w, ...patch } : w));
    saveWidgetLayout(next);
    onChangeWidgets(next);
  };

  return (
    <div className="nx-studio-stack nx-anim-fade-up">
      <NxSectionHeader
        eyebrow={fa ? "ویرایشگر بصری" : "VISUAL WORKBENCH"}
        title={fa ? "ویرایشگر چیدمان (Layout Editor)" : "Visual Layout Editor"}
        description={
          fa
            ? "ویجت‌ها را بکشید و رها کنید، اندازه (S/M/L) را تغییر دهید و پیش‌نمایش زنده Compact و Expanded را ببینید."
            : "Drag and drop widgets to reorder, change sizes (S/M/L), and preview Compact or Expanded layouts live."
        }
        actions={
          <NxButton
            variant="secondary"
            onClick={() => onChangeWidgets(resetWidgetLayout())}
          >
            {fa ? "بازنشانی پیش‌فرض" : "Restore Default"}
          </NxButton>
        }
      />

      {/* Live Preview Canvas */}
      <NxCard
        title={fa ? "پیش‌نمایش زنده داینامیک آیلند" : "Live Island Preview Canvas"}
        badge={
          <div className="nx-mode-pills">
            <button
              type="button"
              className={`nx-mode-pill${previewMode === "compact" ? " active" : ""}`}
              onClick={() => setPreviewMode("compact")}
            >
              {fa ? "حالت فشرده (Compact)" : "Compact Mode"}
            </button>
            <button
              type="button"
              className={`nx-mode-pill${previewMode === "expanded" ? " active" : ""}`}
              onClick={() => setPreviewMode("expanded")}
            >
              {fa ? "حالت باز (Expanded)" : "Expanded Mode"}
            </button>
          </div>
        }
      >
        <div className={`nx-layout-preview-canvas ${previewMode}`}>
          {previewMode === "compact" ? (
            <div className="nx-preview-pill">
              <span className="nx-preview-dot" />
              {visibleInPreview.length === 0 ? (
                <span className="nx-card-subtitle">
                  {fa ? "ویجتی برای حالت فشرده فعال نیست" : "No compact widgets enabled"}
                </span>
              ) : (
                visibleInPreview.map((w) => {
                  const def = widgetById(w.widgetId);
                  return (
                    <span key={w.widgetId} className="nx-preview-chip">
                      {def?.name[language] ?? w.widgetId}
                    </span>
                  );
                })
              )}
            </div>
          ) : (
            <div className="nx-preview-grid">
              {visibleInPreview.map((w) => {
                const def = widgetById(w.widgetId);
                return (
                  <div
                    key={w.widgetId}
                    className={`nx-preview-box${w.size === "lg" ? " span-2" : ""}`}
                  >
                    <span>{def?.name[language] ?? w.widgetId}</span>
                    <NxBadge tone="accent">{w.size.toUpperCase()}</NxBadge>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </NxCard>

      {/* Drag & Drop Module Order & Inspector */}
      <div className="nx-layout-list">
        {widgets.map((inst) => {
          const def = widgetById(inst.widgetId);
          if (!def) return null;
          return (
            <div
              key={inst.widgetId}
              draggable
              onDragStart={(e) => {
                setDragId(inst.widgetId);
                e.dataTransfer.effectAllowed = "move";
                e.dataTransfer.setData("text/plain", inst.widgetId);
              }}
              onDragOver={(e) => {
                e.preventDefault();
                if (overId !== inst.widgetId) setOverId(inst.widgetId);
              }}
              onDrop={(e) => {
                e.preventDefault();
                const src = dragId || e.dataTransfer.getData("text/plain");
                if (src && src !== inst.widgetId) {
                  const next = reorderWidgets(widgets, src, inst.widgetId);
                  saveWidgetLayout(next);
                  onChangeWidgets(next);
                }
                setDragId(null);
                setOverId(null);
              }}
              onDragEnd={() => {
                setDragId(null);
                setOverId(null);
              }}
              className={`nx-layout-row${overId === inst.widgetId ? " drag-over" : ""}`}
            >
              <span className="nx-drag-handle" aria-hidden="true">
                ⠿
              </span>
              <div className="nx-layout-row-info">
                <div className="nx-card-title">{def.name[language]}</div>
                <div className="nx-card-subtitle">{def.description[language]}</div>
              </div>
              <div className="nx-layout-row-controls">
                {def.supportedModes.includes("compact") && (
                  <button
                    type="button"
                    className={`nx-mode-pill${inst.showInCompact ? " active" : ""}`}
                    onClick={() =>
                      updateOne(inst.widgetId, { showInCompact: !inst.showInCompact })
                    }
                  >
                    {fa ? "فشرده" : "Compact"}
                  </button>
                )}
                <button
                  type="button"
                  className="nx-mode-pill"
                  onClick={() =>
                    updateOne(inst.widgetId, { size: cycleWidgetSize(inst.size) })
                  }
                >
                  {inst.size.toUpperCase()}
                </button>
                <NxSwitch
                  checked={inst.enabled}
                  ariaLabel={def.name[language]}
                  onChange={(enabled) => updateOne(inst.widgetId, { enabled })}
                />
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
});

export const StudioWidgetLibraryPanel = memo(function StudioWidgetLibraryPanel({
  language,
  widgets,
  onChangeWidgets,
}: {
  language: "en" | "fa";
  widgets: WidgetInstance[];
  onChangeWidgets: (next: WidgetInstance[]) => void;
}) {
  const fa = language === "fa";
  const [cat, setCat] = useState<"all" | WidgetCategory>("all");
  const [query, setQuery] = useState("");

  const filtered = WIDGET_REGISTRY.filter((def) => {
    if (cat !== "all" && def.category !== cat) return false;
    if (!query.trim()) return true;
    const q = query.toLowerCase();
    return (
      def.name.en.toLowerCase().includes(q) ||
      def.name.fa.toLowerCase().includes(q) ||
      def.description.en.toLowerCase().includes(q)
    );
  });

  const toggleWidget = (id: string, enabled: boolean) => {
    const exists = widgets.some((w) => w.widgetId === id);
    const next = exists
      ? widgets.map((w) => (w.widgetId === id ? { ...w, enabled } : w))
      : [
          ...widgets,
          {
            widgetId: id,
            enabled,
            size: widgetById(id)?.defaultSize ?? "md",
            order: widgets.length,
            showInCompact: widgetById(id)?.supportedModes.includes("compact") ?? false,
            showInExpanded: true,
          },
        ];
    saveWidgetLayout(next);
    onChangeWidgets(next);
  };

  return (
    <div className="nx-studio-stack nx-anim-fade-up">
      <NxSectionHeader
        eyebrow={fa ? "ماژول‌ها" : "MODULAR REGISTRY"}
        title={fa ? "کتابخانه ویجت‌ها (Widget Library)" : "Widget Library"}
        description={
          fa
            ? "ویجت‌های سیستم، رسانه، بهره‌وری و موتورهای هوشمند را فعال یا غیرفعال کنید."
            : "Browse and toggle installed System, Media, Productivity, and Engine widgets."
        }
      />

      <div className="nx-studio-toolbar">
        <input
          type="search"
          className="nx-studio-search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={fa ? "جستجوی ویجت..." : "Search widgets..."}
        />
        <div className="nx-mode-pills">
          {(["all", "system", "media", "productivity", "engines"] as const).map((c) => (
            <button
              key={c}
              type="button"
              className={`nx-mode-pill${cat === c ? " active" : ""}`}
              onClick={() => setCat(c)}
            >
              {c}
            </button>
          ))}
        </div>
      </div>

      <div className="nx-studio-card-grid">
        {filtered.map((def) => {
          const inst = widgets.find((w) => w.widgetId === def.id);
          const enabled = inst?.enabled ?? false;
          return (
            <NxCard
              key={def.id}
              title={def.name[language]}
              subtitle={def.description[language]}
              badge={
                <NxSwitch
                  checked={enabled}
                  ariaLabel={def.name[language]}
                  onChange={(v) => toggleWidget(def.id, v)}
                />
              }
            >
              <div className="nx-ws-actions-row">
                <NxBadge tone="accent">{def.category}</NxBadge>
                <NxBadge>v{def.version}</NxBadge>
                {def.supportedModes.map((m) => (
                  <NxBadge key={m}>{m}</NxBadge>
                ))}
              </div>
            </NxCard>
          );
        })}
      </div>
    </div>
  );
});

export const StudioBehaviorPanel = memo(function StudioBehaviorPanel({
  language,
  islandModePref,
  fullscreenBehavior,
  focusSuppressNotif,
  adaptiveRules,
  onChangeAdaptiveRules,
  onChangeModePref,
  onChangeFullscreen,
  onToggleFocusSuppress,
}: {
  language: "en" | "fa";
  islandModePref: IslandModePreference;
  fullscreenBehavior: "focus" | "hide" | "keep";
  focusSuppressNotif: boolean;
  adaptiveRules: AdaptiveRule[];
  onChangeAdaptiveRules: (rules: AdaptiveRule[]) => void;
  onChangeModePref: (m: IslandModePreference) => void;
  onChangeFullscreen: (b: "focus" | "hide" | "keep") => void;
  onToggleFocusSuppress: (v: boolean) => void;
}) {
  const fa = language === "fa";
  const [newRuleProc, setNewRuleProc] = useState("");

  const updateRule = (id: string, fn: (r: AdaptiveRule) => AdaptiveRule) => {
    const next = adaptiveRules.map((r) => (r.id === id ? fn(r) : r));
    saveAdaptiveRules(next);
    onChangeAdaptiveRules(next);
  };

  const addProcessRule = () => {
    const proc = newRuleProc.trim().toLowerCase();
    if (!proc) return;
    const created: AdaptiveRule = {
      id: `rule-custom-${Date.now()}`,
      name: proc.replace(/\.exe$/i, ""),
      enabled: true,
      condition: { type: "process_running", processNames: [proc] },
      action: { profileId: "gaming", islandMode: "focus", suppressNotifications: true },
    };
    const next = [...adaptiveRules, created];
    saveAdaptiveRules(next);
    onChangeAdaptiveRules(next);
    setNewRuleProc("");
  };

  return (
    <div className="nx-studio-stack nx-anim-fade-up">
      <NxSectionHeader
        eyebrow={fa ? "رفتار تطبیقی" : "ADAPTIVE ENGINE"}
        title={fa ? "رفتار هوشمند (Behavior)" : "Behavior & Adaptive Rules"}
        description={
          fa
            ? "تنظیم حالت پیش‌فرض داینامیک آیلند، رفتار در برنامه‌های تمام‌صفحه/بازی و قوانین خودکار."
            : "Configure how the Dynamic Island responds to media, fullscreen apps, and focus sessions."
        }
      />

      <NxCard
        title={fa ? "حالت پیش‌فرض آیلند" : "Default Island Mode"}
        subtitle={
          fa
            ? "در حالت خودکار (Auto)، آیلند بر اساس پخش رسانه یا بازی/تمام‌صفحه تغییر شکل می‌دهد."
            : "In Auto mode, the Island morphs automatically based on media playback or fullscreen games."
        }
      >
        <div className="nx-mode-pills">
          {ISLAND_MODE_OPTIONS.map((opt) => (
            <button
              key={opt.id}
              type="button"
              className={`nx-mode-pill${islandModePref === opt.id ? " active" : ""}`}
              onClick={() => onChangeModePref(opt.id)}
            >
              {opt.label[language]}
            </button>
          ))}
        </div>
      </NxCard>

      <NxCard
        title={fa ? "رفتار در حالت تمام‌صفحه (Fullscreen)" : "Fullscreen Behavior"}
        subtitle={
          fa
            ? "مشخص کنید هنگام اجرای بازی یا ویدیوی تمام‌صفحه آیلند چگونه رفتار کند."
            : "Choose how the Island behaves when a fullscreen game or app is active."
        }
      >
        <div className="nx-mode-pills">
          {(
            [
              ["focus", fa ? "حالت تمرکز (Focus)" : "Switch to Focus Mode"],
              ["hide", fa ? "مخفی شدن" : "Hide Island"],
              ["keep", fa ? "بدون تغییر" : "Keep Current"],
            ] as const
          ).map(([val, label]) => (
            <button
              key={val}
              type="button"
              className={`nx-mode-pill${fullscreenBehavior === val ? " active" : ""}`}
              onClick={() => onChangeFullscreen(val)}
            >
              {label}
            </button>
          ))}
        </div>
      </NxCard>

      <NxCard
        title={fa ? "بی‌صدا کردن اعلان‌ها در حالت بازی/تمرکز" : "Suppress Notifications in Focus Mode"}
        subtitle={
          fa
            ? "از نمایش اعلان‌های غیرضروری NEXORA هنگام بازی یا تمرکز جلوگیری می‌کند."
            : "Prevents non-critical NEXORA toasts from interrupting fullscreen games."
        }
        badge={
          <NxSwitch
            checked={focusSuppressNotif}
            ariaLabel="Suppress notifications in Focus mode"
            onChange={onToggleFocusSuppress}
          />
        }
      />

      <NxCard
        title={fa ? "قوانین تطبیقی (Adaptive Rules)" : "Adaptive Rules Engine"}
        subtitle={
          fa
            ? "قوانین خودکار برای بازی، رسانه و تمام‌صفحه. انتخاب دستی حالت آیلند همیشه اولویت بالاتری دارد."
            : "Automatic rules for games, media, and fullscreen apps. Manual mode selections always take priority."
        }
        badge={
          <NxButton
            variant="ghost"
            onClick={() => onChangeAdaptiveRules(resetAdaptiveRules())}
          >
            {fa ? "بازنشانی قوانین" : "Reset Rules"}
          </NxButton>
        }
      >
        <div className="nx-layout-list">
          {adaptiveRules.map((rule) => (
            <div key={rule.id} className="nx-layout-row" style={{ cursor: "default" }}>
              <div className="nx-layout-row-info">
                <div className="nx-card-title">{rule.name}</div>
                <div className="nx-card-subtitle">
                  {rule.condition.type === "process_running"
                    ? `IF process: ${rule.condition.processNames.slice(0, 4).join(", ")}${
                        rule.condition.processNames.length > 4 ? "…" : ""
                      } → ${rule.action.islandMode}`
                    : rule.condition.type === "media_playing"
                      ? `IF media playing (${rule.condition.sourceFilter || "any player"}) → ${rule.action.islandMode}`
                      : `IF fullscreen app active → ${rule.action.islandMode}`}
                </div>
              </div>
              <div className="nx-layout-row-controls">
                <NxBadge tone={rule.enabled ? "accent" : "neutral"}>
                  {rule.action.islandMode}
                </NxBadge>
                <NxSwitch
                  checked={rule.enabled}
                  ariaLabel={rule.name}
                  onChange={(enabled) => updateRule(rule.id, (r) => ({ ...r, enabled }))}
                />
              </div>
            </div>
          ))}
        </div>
        <div className="nx-studio-toolbar" style={{ marginTop: 10 }}>
          <input
            type="text"
            className="nx-studio-search"
            value={newRuleProc}
            onChange={(e) => setNewRuleProc(e.target.value)}
            placeholder={
              fa
                ? "افزودن برنامه/بازی جدید (مثلاً valorant.exe)..."
                : "Add custom app/game exe (e.g. blender.exe)..."
            }
          />
          <NxButton variant="primary" onClick={addProcessRule}>
            {fa ? "+ افزودن قانون" : "+ Add Rule"}
          </NxButton>
        </div>
      </NxCard>
    </div>
  );
});

export const StudioProfilesPanel = memo(function StudioProfilesPanel({
  language,
  profiles,
  activeProfileId,
  onChangeProfiles,
  onSelectProfile,
}: {
  language: "en" | "fa";
  profiles: NexoraProfile[];
  activeProfileId: string;
  onChangeProfiles: (next: NexoraProfile[]) => void;
  onSelectProfile: (profile: NexoraProfile) => void;
}) {
  const fa = language === "fa";
  const [newName, setNewName] = useState("");
  const [ioMsg, setIoMsg] = useState<string | null>(null);

  const handleCreate = () => {
    const trimmed = newName.trim();
    if (!trimmed) return;
    const base = profiles.find((p) => p.id === activeProfileId) ?? profiles[0];
    const created: NexoraProfile = {
      id: `custom-${Date.now()}`,
      name: trimmed,
      description: fa ? "پروفایل سفارشی کاربر" : "Custom user profile",
      islandMode: base?.islandMode ?? "auto",
      compactWidgets: base?.compactWidgets.map((w) => ({ ...w })) ?? [],
      expandedWidgets: base?.expandedWidgets.map((w) => ({ ...w })) ?? [],
    };
    const next = [...profiles, created];
    saveProfiles(next);
    onChangeProfiles(next);
    setNewName("");
  };

  const handleDuplicate = (p: NexoraProfile) => {
    const copy: NexoraProfile = {
      ...p,
      id: `copy-${Date.now()}`,
      name: `${p.name} (Copy)`,
      isDefault: false,
    };
    const next = [...profiles, copy];
    saveProfiles(next);
    onChangeProfiles(next);
  };

  const handleDelete = (id: string) => {
    if (profiles.length <= 1) return;
    const next = profiles.filter((p) => p.id !== id);
    saveProfiles(next);
    onChangeProfiles(next);
    if (activeProfileId === id && next[0]) {
      onSelectProfile(next[0]);
    }
  };

  const handleExport = () => {
    const json = JSON.stringify(profiles, null, 2);
    navigator.clipboard?.writeText(json).catch(() => {});
    setIoMsg(
      fa
        ? "پروفایل‌ها به‌صورت JSON در کلیپ‌بورد کپی شدند."
        : "Profiles JSON copied to clipboard.",
    );
  };

  const handleImport = () => {
    const raw = window.prompt(
      fa ? "متن JSON پروفایل‌ها را وارد کنید:" : "Paste exported Profiles JSON:",
    );
    if (!raw) return;
    try {
      const parsed = JSON.parse(raw) as NexoraProfile[];
      if (!Array.isArray(parsed) || parsed.length === 0) throw new Error("Invalid");
      saveProfiles(parsed);
      onChangeProfiles(parsed);
      setIoMsg(fa ? "پروفایل‌ها با موفقیت وارد شدند." : "Profiles imported successfully.");
    } catch {
      setIoMsg(fa ? "فرمت JSON نامعتبر است." : "Invalid JSON format.");
    }
  };

  return (
    <div className="nx-studio-stack nx-anim-fade-up">
      <NxSectionHeader
        eyebrow={fa ? "پروفایل‌ها" : "WORKFLOW PROFILES"}
        title={fa ? "مدیریت پروفایل‌ها (Profiles)" : "Profiles"}
        description={
          fa
            ? "بین پروفایل‌های Minimal، Media، Gaming و Productivity جابه‌جا شوید یا پروفایل اختصاصی بسازید."
            : "Switch between Minimal, Media, Gaming, and Productivity or create and export custom profiles."
        }
        actions={
          <div className="nx-ws-actions-row">
            <NxButton variant="secondary" onClick={handleExport}>
              {fa ? "خروجی JSON" : "Export"}
            </NxButton>
            <NxButton variant="ghost" onClick={handleImport}>
              {fa ? "ورودی JSON" : "Import"}
            </NxButton>
          </div>
        }
      />

      {ioMsg && <NxBadge tone="accent">{ioMsg}</NxBadge>}

      <div className="nx-studio-toolbar">
        <input
          type="text"
          className="nx-studio-search"
          value={newName}
          onChange={(e) => setNewName(e.target.value)}
          placeholder={fa ? "نام پروفایل جدید..." : "New profile name..."}
        />
        <NxButton variant="primary" onClick={handleCreate}>
          {fa ? "+ ساخت پروفایل" : "+ Create Profile"}
        </NxButton>
      </div>

      <div className="nx-studio-card-grid">
        {profiles.map((p) => {
          const isActive = p.id === activeProfileId;
          return (
            <NxCard
              key={p.id}
              title={p.name}
              subtitle={p.description}
              badge={
                isActive ? (
                  <NxBadge tone="success">{fa ? "فعال" : "Active"}</NxBadge>
                ) : (
                  <NxBadge>{p.islandMode}</NxBadge>
                )
              }
            >
              <div className="nx-ws-actions-row">
                <NxButton
                  variant={isActive ? "secondary" : "primary"}
                  onClick={() => {
                    applyProfileLayout(p);
                    onSelectProfile(p);
                  }}
                >
                  {isActive ? (fa ? "انتخاب‌شده" : "Selected") : fa ? "اعمال" : "Apply"}
                </NxButton>
                <NxButton variant="ghost" onClick={() => handleDuplicate(p)}>
                  {fa ? "کپی" : "Duplicate"}
                </NxButton>
                {!p.isDefault && (
                  <NxButton variant="ghost" onClick={() => handleDelete(p.id)}>
                    {fa ? "حذف" : "Delete"}
                  </NxButton>
                )}
              </div>
            </NxCard>
          );
        })}
      </div>
    </div>
  );
});

export const StudioExtensionsPanel = memo(function StudioExtensionsPanel({
  language,
}: {
  language: "en" | "fa";
}) {
  const fa = language === "fa";
  return (
    <div className="nx-studio-stack nx-anim-fade-up">
      <NxSectionHeader
        eyebrow="NEXORA MODULE API"
        title={fa ? "افزونه‌ها (Extensions)" : "Extensions"}
        description={
          fa
            ? "معماری ماژولار رجیستری NEXORA 2.0 برای ویجت‌ها و افزونه‌های امن آینده آماده است."
            : "NEXORA 2.0's declarative Widget Registry is ready for sandboxed future extensions."
        }
      />
      <NxCard
        title="NEXORA Widget Registry API"
        subtitle={
          fa
            ? "تمامی ویجت‌های داخلی از ساختار یکپارچه WidgetDefinition (نسخه 2.0.0) پیروی می‌کنند."
            : "All built-in widgets follow the typed WidgetDefinition v2.0.0 contract with no unsafe dynamic script execution."
        }
        badge={<NxBadge tone="success">API v2.0</NxBadge>}
      >
        <NxMeter value={100} color="var(--nx-accent-primary)" label="Core" valueText={`${WIDGET_REGISTRY.length} built-in`} />
      </NxCard>
    </div>
  );
});

export const StudioAboutPanel = memo(function StudioAboutPanel({
  language,
  appVersion,
}: {
  language: "en" | "fa";
  appVersion: string;
}) {
  const fa = language === "fa";
  return (
    <div className="nx-studio-stack nx-anim-fade-up">
      <NxSectionHeader
        eyebrow="NEXORA 2.0"
        title={fa ? "درباره NEXORA" : "About NEXORA"}
        description={
          fa
            ? "محیط کنترل دسکتاپ هوشمند، ماژولار و سازگار برای ویندوز ۱۰ و ۱۱."
            : "Adaptive, modular floating desktop control environment for Windows 10/11."
        }
      />
      <NxCard title="NEXORA Desktop Environment" badge={<NxBadge tone="accent">v{appVersion}</NxBadge>}>
        <div className="nx-widget-stack" style={{ fontSize: 12.5, color: "var(--island-subtext)" }}>
          <div>{fa ? "معماری: Tauri v2 + Rust + React 18 + TypeScript" : "Stack: Tauri v2 + Rust + React 18 + TypeScript"}</div>
          <div>{fa ? "کپی‌رایت: Copyright © 2026 Taha Arefi" : "Copyright © 2026 Taha Arefi"}</div>
          <div>
            {fa ? "تلگرام: " : "Telegram: "}
            <a
              href="https://t.me/tha_arf"
              target="_blank"
              rel="noopener noreferrer"
              style={{ direction: "ltr", color: "var(--accent, #38bdf8)", textDecoration: "none", fontWeight: 600 }}
            >
              @tha_arf
            </a>
          </div>
          <div>
            {fa ? "ایمیل: " : "Email: "}
            <a
              href="mailto:thaarfknight@gmail.com"
              style={{ direction: "ltr", color: "var(--accent, #38bdf8)", textDecoration: "none", fontWeight: 600 }}
            >
              thaarfknight@gmail.com
            </a>
          </div>
          <div>{fa ? "مجوز: MIT OR Apache-2.0" : "License: MIT OR Apache-2.0"}</div>
          <div>
            {fa
              ? "سازگار کامل با تسک‌بار بومی ویندوز (هرگز تسک‌بار ویندوز را مخفی یا جایگزین نمی‌کند)."
              : "100% non-intrusive: preserves the native Windows Taskbar, Start, and System Tray."}
          </div>
        </div>
      </NxCard>
    </div>
  );
});

import { invoke } from "@tauri-apps/api/core";
import { memo, useEffect, useState } from "react";
import { SCENE_META, type VisualizerColorSource, type VisualizerSceneId } from "../visualizer/types";
import { VisualizerCanvas } from "../visualizer/VisualizerCanvas";

export interface VisualizerLyricsSettingsValues {
  visualizer_enabled: boolean;
  visualizer_scene: string;
  visualizer_sensitivity_pct: number;
  visualizer_smoothing_pct: number;
  visualizer_bar_count: number;
  visualizer_mirror: boolean;
  visualizer_fps_cap: number;
  visualizer_color_source: string;
  visualizer_custom_color: string;
  visualizer_reduce_flashing: boolean;
  visualizer_show_in_compact: boolean;
  visualizer_peek_pulse: boolean;
  visualizer_a_weighting: boolean;
  lyrics_enabled: boolean;
  lyrics_consent: boolean;
  lyrics_sources: string[];
  lyrics_offset_ms: number;
  lyrics_font_size: number;
  lyrics_show_mode: string;
  lyrics_only_spotify: boolean;
  lyrics_translate_enabled: boolean;
  lyrics_duration_tolerance_ms: number;
}

interface CacheStats {
  total_entries: number;
  synced_entries: number;
  negative_entries: number;
  saved_offsets: number;
}

export interface VisualizerLyricsSettingsProps {
  language: "en" | "fa";
  values: VisualizerLyricsSettingsValues;
  onPatch: (patch: Partial<VisualizerLyricsSettingsValues>) => void;
}

export const VisualizerLyricsSettings = memo(function VisualizerLyricsSettings({
  language,
  values,
  onPatch,
}: VisualizerLyricsSettingsProps) {
  const fa = language === "fa";
  const [cacheStats, setCacheStats] = useState<CacheStats | null>(null);
  const [hasMxmKey, setHasMxmKey] = useState(false);
  const [mxmInput, setMxmInput] = useState("");
  const [mxmSavedMsg, setMxmSavedMsg] = useState("");

  const refreshStats = () => {
    invoke<CacheStats>("get_lyrics_cache_stats")
      .then(setCacheStats)
      .catch(() => {});
    invoke<boolean>("get_musixmatch_api_key_status")
      .then(setHasMxmKey)
      .catch(() => {});
  };

  useEffect(() => {
    refreshStats();
  }, []);

  const saveMxmKey = async () => {
    try {
      await invoke("set_musixmatch_api_key", { key: mxmInput });
      setMxmInput("");
      setHasMxmKey(true);
      setMxmSavedMsg(fa ? "کلید با امنیت ذخیره شد." : "Key saved securely.");
    } catch (e) {
      setMxmSavedMsg(String(e));
    }
  };

  const deleteMxmKey = async () => {
    await invoke("delete_musixmatch_api_key").catch(() => {});
    setHasMxmKey(false);
    setMxmSavedMsg(fa ? "کلید حذف شد." : "Key removed.");
  };

  const clearCache = async () => {
    await invoke("clear_lyrics_cache").catch(() => {});
    refreshStats();
  };

  const toggleSource = (src: "lrclib" | "musixmatch") => {
    const cur = values.lyrics_sources ?? ["lrclib"];
    const next = cur.includes(src) ? cur.filter((s) => s !== src) : [...cur, src];
    onPatch({ lyrics_sources: next.length ? next : ["lrclib"] });
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 18 }} dir={fa ? "rtl" : "ltr"}>
      {/* ===================== VISUALIZER SECTION ===================== */}
      <section className="settings-card">
        <div className="settings-section-title">
          {fa ? "موتور ویژوالایزر صوتی زنده" : "Real-Time Audio Visualizer"}
        </div>

        <label className="settings-row">
          <span>{fa ? "فعال‌سازی ویژوالایزر" : "Enable Visualizer"}</span>
          <input
            type="checkbox"
            checked={values.visualizer_enabled}
            onChange={(e) => onPatch({ visualizer_enabled: e.target.checked })}
          />
        </label>

        <div style={{ marginTop: 8 }}>
          <div style={{ fontSize: 12, opacity: 0.78 }}>
            {fa ? "انتخاب صحنه (پیش‌نمایش زنده)" : "Scene Picker (Live Preview Thumbnails)"}
          </div>
          <div className="nx-vis-thumb-grid">
            {SCENE_META.map((s) => {
              const active = values.visualizer_scene === s.id;
              return (
                <button
                  key={s.id}
                  type="button"
                  className={`nx-vis-thumb-card ${active ? "active" : ""}`}
                  onClick={() => onPatch({ visualizer_scene: s.id })}
                >
                  <VisualizerCanvas
                    scene={s.id as VisualizerSceneId}
                    width={96}
                    height={44}
                    active={values.visualizer_enabled}
                    targetFps={24}
                    mirror={values.visualizer_mirror}
                    reduceFlashing={values.visualizer_reduce_flashing}
                    colorSource={values.visualizer_color_source as VisualizerColorSource}
                    customColor={values.visualizer_custom_color}
                    dspConfig={{
                      band_count: values.visualizer_bar_count,
                      a_weighting: values.visualizer_a_weighting,
                      sensitivity: values.visualizer_sensitivity_pct / 100,
                      smoothing: values.visualizer_smoothing_pct / 100,
                      sample_rate: 48_000,
                    }}
                    previewOnly
                  />
                  <span>{fa ? s.label.fa : s.label.en}</span>
                </button>
              );
            })}
          </div>
        </div>

        <label className="settings-slider-row">
          <span>
            {fa ? "حساسیت" : "Sensitivity"} ({values.visualizer_sensitivity_pct}%)
          </span>
          <input
            type="range"
            min={25}
            max={250}
            step={5}
            value={values.visualizer_sensitivity_pct}
            onChange={(e) => onPatch({ visualizer_sensitivity_pct: Number(e.target.value) })}
          />
        </label>

        <label className="settings-slider-row">
          <span>
            {fa ? "نرمی حرکت" : "Smoothing"} ({values.visualizer_smoothing_pct}%)
          </span>
          <input
            type="range"
            min={10}
            max={92}
            step={2}
            value={values.visualizer_smoothing_pct}
            onChange={(e) => onPatch({ visualizer_smoothing_pct: Number(e.target.value) })}
          />
        </label>

        <div className="settings-row">
          <span>{fa ? "تعداد باندهای فرکانسی" : "Bar / Band Count"}</span>
          <select
            value={values.visualizer_bar_count}
            onChange={(e) => onPatch({ visualizer_bar_count: Number(e.target.value) })}
          >
            <option value={24}>24</option>
            <option value={48}>48</option>
            <option value={96}>96</option>
          </select>
        </div>

        <div className="settings-row">
          <span>{fa ? "سقف نرخ فریم (FPS)" : "FPS Cap"}</span>
          <select
            value={values.visualizer_fps_cap}
            onChange={(e) => onPatch({ visualizer_fps_cap: Number(e.target.value) })}
          >
            <option value={30}>30 FPS</option>
            <option value={60}>60 FPS</option>
          </select>
        </div>

        <div className="settings-row">
          <span>{fa ? "منبع رنگ" : "Color Source"}</span>
          <select
            value={values.visualizer_color_source}
            onChange={(e) => onPatch({ visualizer_color_source: e.target.value })}
          >
            <option value="album">{fa ? "کاور آلبوم (هوشمند)" : "Album Art (Auto)"}</option>
            <option value="theme">{fa ? "رنگ تم فعال" : "Active Theme Accent"}</option>
            <option value="custom">{fa ? "رنگ سفارشی" : "Custom Color"}</option>
          </select>
        </div>

        {values.visualizer_color_source === "custom" && (
          <label className="settings-row">
            <span>{fa ? "رنگ سفارشی" : "Custom Color"}</span>
            <input
              type="color"
              value={values.visualizer_custom_color}
              onChange={(e) => onPatch({ visualizer_custom_color: e.target.value })}
            />
          </label>
        )}

        <label className="settings-row">
          <span>{fa ? "تقارن آینه‌ای میله‌ها" : "Mirror Bars"}</span>
          <input
            type="checkbox"
            checked={values.visualizer_mirror}
            onChange={(e) => onPatch({ visualizer_mirror: e.target.checked })}
          />
        </label>

        <label className="settings-row">
          <span>{fa ? "کاهش چشمک‌زدن (< ۳ هرتز، ایمن)" : "Reduce Flashing (< 3 Hz safe cap)"}</span>
          <input
            type="checkbox"
            checked={values.visualizer_reduce_flashing}
            onChange={(e) => onPatch({ visualizer_reduce_flashing: e.target.checked })}
          />
        </label>

        <label className="settings-row">
          <span>{fa ? "نمایش مینی ویژوالایزر در حالت فشرده" : "Show Mini Visualizer in Compact Bar"}</span>
          <input
            type="checkbox"
            checked={values.visualizer_show_in_compact}
            onChange={(e) => onPatch({ visualizer_show_in_compact: e.target.checked })}
          />
        </label>

        <label className="settings-row">
          <span>{fa ? "حالت Peek (نبض ملایم روی نوار ۴ پیکسلی مخفی)" : "Peek Mode (Gentle beat pulse on 4px handle)"}</span>
          <input
            type="checkbox"
            checked={values.visualizer_peek_pulse}
            onChange={(e) => onPatch({ visualizer_peek_pulse: e.target.checked })}
          />
        </label>
      </section>

      {/* ===================== LYRICS SECTION ===================== */}
      <section className="settings-card">
        <div className="settings-section-title">
          {fa ? "موتور متن هماهنگ آهنگ (Lyrics)" : "Synced Lyrics Engine"}
        </div>

        <label className="settings-row">
          <span>{fa ? "فعال‌سازی لیریکس" : "Enable Synced Lyrics"}</span>
          <input
            type="checkbox"
            checked={values.lyrics_enabled}
            onChange={(e) => onPatch({ lyrics_enabled: e.target.checked })}
          />
        </label>

        <label className="settings-row">
          <span>{fa ? "اجازه ارسال عنوان آهنگ برای جستجو (حریم خصوصی)" : "Allow Online Lyrics Lookup (Consent)"}</span>
          <input
            type="checkbox"
            checked={values.lyrics_consent}
            onChange={(e) => onPatch({ lyrics_consent: e.target.checked })}
          />
        </label>

        <p style={{ fontSize: 11.5, opacity: 0.72, margin: "4px 0 8px", lineHeight: 1.5 }}>
          {fa
            ? "حریم خصوصی: تنها نام خواننده، عنوان آهنگ، آلبوم و مدت‌زمان به LRCLIB ارسال می‌شود و نتایج صرفاً روی سیستم شما کش می‌گردد. بدون نیاز به لاگین اسپاتیفای."
            : "Privacy: Only artist, title, album, and duration are sent to LRCLIB (and Musixmatch if you add your own key). Cached locally for offline use; zero telemetry."}
        </p>

        <div className="settings-row">
          <span>{fa ? "نحوه نمایش" : "Display Mode"}</span>
          <select
            value={values.lyrics_show_mode}
            onChange={(e) => onPatch({ lyrics_show_mode: e.target.value })}
          >
            <option value="strip">{fa ? "نوار زیر بار فشرده (Lyric Strip)" : "Lyric Strip below Compact Bar"}</option>
            <option value="compact">{fa ? "جایگزین خط خواننده در بار فشرده" : "Replace Artist Line in Compact Bar"}</option>
            <option value="expanded">{fa ? "فقط در تب Lyrics پنل باز" : "Expanded Panel Lyrics Tab Only"}</option>
          </select>
        </div>

        <label className="settings-slider-row">
          <span>
            {fa ? "آفست زمانی سراسری" : "Global Timing Offset"} ({values.lyrics_offset_ms >= 0 ? `+${values.lyrics_offset_ms}` : values.lyrics_offset_ms} ms)
          </span>
          <input
            type="range"
            min={-2000}
            max={2000}
            step={50}
            value={values.lyrics_offset_ms}
            onChange={(e) => onPatch({ lyrics_offset_ms: Number(e.target.value) })}
          />
        </label>

        <label className="settings-slider-row">
          <span>
            {fa ? "اندازه فونت لیریکس" : "Lyrics Font Size"} ({values.lyrics_font_size}px)
          </span>
          <input
            type="range"
            min={12}
            max={22}
            step={1}
            value={values.lyrics_font_size}
            onChange={(e) => onPatch({ lyrics_font_size: Number(e.target.value) })}
          />
        </label>

        <label className="settings-row">
          <span>{fa ? "فقط برای Spotify فعال باشد" : "Only for Spotify"}</span>
          <input
            type="checkbox"
            checked={values.lyrics_only_spotify}
            onChange={(e) => onPatch({ lyrics_only_spotify: e.target.checked })}
          />
        </label>

        <label className="settings-row">
          <span>{fa ? "نمایش ترجمه زیر متن (با موتور ترجمه نکسورا)" : "Show Translated Line (uses Nexora Translator)"}</span>
          <input
            type="checkbox"
            checked={values.lyrics_translate_enabled}
            onChange={(e) => onPatch({ lyrics_translate_enabled: e.target.checked })}
          />
        </label>

        <div className="settings-row">
          <span>{fa ? "منابع لیریکس" : "Lyrics Sources"}</span>
          <div style={{ display: "flex", gap: 10, fontSize: 12 }}>
            <label style={{ display: "flex", gap: 4, alignItems: "center" }}>
              <input
                type="checkbox"
                checked={values.lyrics_sources.includes("lrclib")}
                onChange={() => toggleSource("lrclib")}
              />
              LRCLIB
            </label>
            <label style={{ display: "flex", gap: 4, alignItems: "center" }}>
              <input
                type="checkbox"
                checked={values.lyrics_sources.includes("musixmatch")}
                onChange={() => toggleSource("musixmatch")}
              />
              Musixmatch
            </label>
          </div>
        </div>

        <div style={{ display: "flex", gap: 6, alignItems: "center", marginTop: 6 }}>
          <input
            type="password"
            placeholder={
              hasMxmKey
                ? fa
                  ? "کلید Musixmatch ذخیره شده (برای تغییر وارد کنید)"
                  : "Musixmatch key saved (enter to replace)"
                : fa
                  ? "کلید API اختیاری Musixmatch"
                  : "Optional Musixmatch API key"
            }
            value={mxmInput}
            onChange={(e) => setMxmInput(e.target.value)}
            style={{ flex: 1, padding: "6px 8px", borderRadius: 8 }}
          />
          <button type="button" className="mini-btn" onClick={saveMxmKey} disabled={!mxmInput.trim()}>
            {fa ? "ذخیره" : "Save"}
          </button>
          {hasMxmKey && (
            <button type="button" className="mini-btn" onClick={deleteMxmKey}>
              {fa ? "حذف" : "Remove"}
            </button>
          )}
        </div>
        {mxmSavedMsg && <div style={{ fontSize: 11, opacity: 0.8, marginTop: 4 }}>{mxmSavedMsg}</div>}

        <div className="settings-row" style={{ marginTop: 10 }}>
          <span style={{ fontSize: 12, opacity: 0.85 }}>
            {cacheStats
              ? fa
                ? `کش آفلاین: ${cacheStats.total_entries} آهنگ (${cacheStats.synced_entries} هماهنگ)`
                : `Offline Cache: ${cacheStats.total_entries} tracks (${cacheStats.synced_entries} synced)`
              : fa
                ? "کش آفلاین"
                : "Offline Cache"}
          </span>
          <button type="button" className="mini-btn" onClick={clearCache}>
            {fa ? "پاک‌سازی کش" : "Clear Cache"}
          </button>
        </div>
      </section>
    </div>
  );
});

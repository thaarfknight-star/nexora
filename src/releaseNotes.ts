export interface ReleaseEntry {
  version: string;
  date: string;
  title: {
    en: string;
    fa: string;
  };
  features: {
    en: string[];
    fa: string[];
  };
  fixes: {
    en: string[];
    fa: string[];
  };
}

export const RELEASE_NOTES: readonly ReleaseEntry[] = [
  {
    version: "2.4.1",
    date: "2026-12-16",
    title: {
      en: "NEXORA 2.4.1 — UI/UX Craft, Contrast & Accessibility Polish",
      fa: "نکسورا ۲.۴.۱ — بهینه‌سازی رابط کاربری، کنتراست و دسترس‌پذیری",
    },
    features: {
      en: [
        "Upgraded OLED dark theme contrast tokens for WCAG AA readability, added subtle 1px specular highlights on cards, and refined dark scrollbars and text selection.",
        "Applied tabular numerals (tabular-nums) across timers, progress indicators, and numeric readouts, plus refined heading typography and tactile button micro-interactions.",
      ],
      fa: [
        "بهبود کنتراست تم تاریک OLED مطابق استاندارد WCAG AA، افزودن لبه‌های ظریف نورانی به کارت‌ها و یکدست‌سازی اسکرول‌بار و رنگ انتخاب متن.",
        "اعمال اعداد هم‌عرض (tabular-nums) برای تایمرها و شمارنده‌ها، بهبود تایپوگرافی تیترها و بازخورد لمسی دکمه‌ها.",
      ],
    },
    fixes: {
      en: [
        "Added universal :focus-visible keyboard focus rings across all interactive controls and hardened prefers-reduced-motion support.",
      ],
      fa: [
        "افزودن حلقه فوکوس کیبورد (:focus-visible) برای تمام کنترل‌ها و تکمیل پشتیبانی از کاهش حرکت (prefers-reduced-motion).",
      ],
    },
  },
  {
    version: "2.4.0",
    date: "2026-12-14",
    title: {
      en: "NEXORA 2.4 — Simple 1-Click Subtitles & Live Dubbing UI",
      fa: "نکسورا ۲.۴ — رابط کاربری ساده و تک‌کلیکی زیرنویس و دوبله زنده",
    },
    features: {
      en: [
        "Redesigned Settings → Integrations with a Simple-First Quick Control Hub: two clear cards for Live Subtitles (Nexora-MT v4 / Online Free) and Persian Live Dubbing with 1-click full setup and instant Start/Stop.",
        "1-Click Setup for Dubbing now installs Whisper, the Persian Voice engine, and Nexora-MT v4 automatically in one step—no more jumping between separate panels.",
        "Moved power-user controls (model sizes, API keys, voice cloning, custom CSS) into a clean collapsible Advanced Settings drawer.",
      ],
      fa: [
        "بازطراحی کامل بخش موتورها (Integrations) با رابط کاربری ساده و تک‌کلیکی: دو کارت شفاف برای زیرنویس زنده (Nexora-MT v4 / آنلاین رایگان) و دوبله زنده فارسی.",
        "دکمه «نصب کامل دوبله (۱ کلیک)» به‌صورت خودکار موتور شنیداری Whisper، صدای فارسی و مدل ترجمه آفلاین Nexora-MT v4 را یکجا نصب می‌کند.",
        "انتقال تنظیمات تخصصی (سایز مدل‌ها، کلید API، کلون صدا و CSS زیرنویس) به بخش تاشوی «تنظیمات پیشرفته».",
      ],
    },
    fixes: {
      en: [
        "Removed leftover 'Nexora-Voice v1' label confusion and allowed testing Persian dubbing voice immediately once downloaded.",
        "Added a unified Audio Source selector recommending 'All Computer Audio' for reliable Chrome/YouTube capture.",
      ],
      fa: [
        "حذف برچسب گیج‌کننده v1 و امکان تست صدای دوبله بلافاصله پس از دانلود صدا.",
        "یکپارچه‌سازی انتخاب منبع صدا با پیشنهاد «کل صدای کامپیوتر» برای ضبط بی‌خطای یوتیوب و مرورگر کروم.",
      ],
    },
  },
  {
    version: "2.3.1",
    date: "2026-12-14",
    title: {
      en: "NEXORA 2.3.1 — Nexora-Voice Live Dubbing Engine Fixes",
      fa: "نکسورا ۲.۳.۱ — رفع مشکلات موتور دوبله زنده Nexora-Voice",
    },
    features: {
      en: [
        "Upgraded live dubbing audio playback to native Windows WASAPI multimedia output (with PlaySoundW fallback), eliminating silence when System Sounds are muted or on non-standard DAC sample rates.",
        "Reduced continuous-speech dubbing phrase cap from 10s to 5s for noticeably faster live response.",
      ],
      fa: [
        "ارتقای پخش صدای دوبله زنده به خروجی بومی WASAPI ویندوز (با جایگزین خودکار PlaySoundW) تا حتی در صورت بی‌صدا بودن System Sounds یا کارت‌های صدای حرفه‌ای، صدا بدون مشکل پخش شود.",
        "کاهش سقف بافر جملات پیوسته از ۱۰ ثانیه به ۵ ثانیه برای شروع سریع‌تر دوبله زنده.",
      ],
    },
    fixes: {
      en: [
        "Fixed pitch shifting for auto-gender female voice & voice clones by resampling PCM cleanly at 22050 Hz instead of writing non-standard WAV header rates.",
        "Fixed silent dubbing failures when Nexora-MT v4 was not yet downloaded by adding automatic Google Free fallback and surfacing real-time error messages in Settings.",
        "Fixed Whisper model & cloned voice resolution plus Dynamic Island quick-toggle capture-mode sync.",
      ],
      fa: [
        "رفع خطای تغییر زیر و بم صدا (صدای خودکار خانم و کلون صدا) با بازنمونه‌برداری واقعی PCM در نرخ استاندارد ۲۲ کیلوهرتز.",
        "رفع سکوت بدون خطا در صورت دانلود نشدن مدل آفلاین v4 با جایگزینی خودکار ترجمه آنلاین و نمایش دقیق خطاها در تنظیمات.",
        "رفع مشکل تشخیص خودکار مدل Whisper و صدای کلون‌شده، و همگام‌سازی منبع صدا در دکمه سریع داینامیک آیلند.",
      ],
    },
  },
  {
    version: "2.3.0",
    date: "2026-12-14",
    title: {
      en: "NEXORA 2.3 — Nexora-MT v4 Offline Translator (RoPE + GQA)",
      fa: "نکسورا ۲.۳ — مدل ترجمه آفلاین Nexora-MT v4 (معماری RoPE + GQA)",
    },
    features: {
      en: [
        "Upgraded the built-in offline English → Persian subtitle & dubbing model to Nexora-MT v4 (~57.8 MB, Per-Row INT8 .nxmt v3) with a 12-layer deep encoder, 2-layer fast decoder, Grouped-Query Attention (GQA), and RoPE.",
        "Added native pure-Rust .nxmt v3 inference support (RoPE + GQA) in nexora_mt.rs while keeping full backwards compatibility with v1/v2 models.",
        "One-click Download / Update in Settings → Engines with fail-closed SHA-256 verification and automatic cleanup of older v1/v2 model files.",
      ],
      fa: [
        "ارتقای مدل ترجمه آفلاین انگلیسی به فارسی (زیرنویس و دوبله زنده) به Nexora-MT v4 (حدود ۵۷.۸ مگابایت، فرمت .nxmt v3) با انکودر عمیق ۱۲ لایه، دیکودر سریع ۲ لایه، معماری GQA و RoPE.",
        "افزودن پشتیبانی کامل از فرمت .nxmt v3 (RoPE + GQA) در موتور بومی Rust با حفظ سازگاری با نسخه‌های قبلی.",
        "دانلود و آپدیت تک‌کلیکی در تنظیمات موتورها با تایید SHA-256 و پاکسازی خودکار فایل‌های مدل قدیمی v1 و v2.",
      ],
    },
    fixes: {
      en: [
        "Updated offline translation labels and progress indicators across Settings and Dynamic Island for Nexora-MT v4.",
      ],
      fa: [
        "به‌روزرسانی برچسب‌ها و وضعیت دانلود موتور ترجمه آفلاین در تنظیمات و داینامیک آیلند برای نسخه Nexora-MT v4.",
      ],
    },
  },
  {
    version: "2.2.0",
    date: "2026-12-03",
    title: {
      en: "NEXORA 2.2 — Unified Custom Setup & Verified Updater",
      fa: "نکسورا ۲.۲ — نصاب اختصاصی یکپارچه و آپدیتر امن",
    },
    features: {
      en: [
        "Unified custom Nexora Setup & Updater (crates/nexora-setup + crates/nexora-installer-core) styled in Nexora 2.0 Near Black / Electric Indigo glass with full EN/FA RTL support.",
        "Sealed zstd block payload with per-file + master SHA-256 verification, atomic replace with rollback, legacy NSIS migration, and silent CLI switches.",
        "Built-in Ed25519 + SHA-256 verified custom updater replacing tauri-plugin-updater while preserving deterministic pre-exit cleanup.",
      ],
      fa: [
        "نصاب و آپدیتر اختصاصی و یکپارچه Nexora با طراحی شیشه‌ای تیره نکسورا ۲.۰ و پشتیبانی کامل فارسی/RTL.",
        "بسته‌بندی امن zstd با بررسی دوگانه SHA-256 و امضای Ed25519، جایگزینی اتمیک با Rollback و مهاجرت خودکار از NSIS قبلی.",
        "آپدیتر اختصاصی جایگزین پلاگین پیش‌فرض با حفظ کامل مراحل پاکسازی امن پیش از خروج.",
      ],
    },
    fixes: {
      en: [
        "Automatic Windows shell icon cache refresh (SHChangeNotify) on install and update.",
      ],
      fa: [
        "به‌روزرسانی خودکار کش آیکون ویندوز (SHChangeNotify) هنگام نصب و آپدیت.",
      ],
    },
  },
  {
    version: "2.1.0",
    date: "2026-12-01",
    title: {
      en: "NEXORA 2.1 — Real-Time Audio Visualizer & Synced Lyrics",
      fa: "نکسورا ۲.۱ — ویژوالایزر صوتی زنده و موتور متن هماهنگ آهنگ",
    },
    features: {
      en: [
        "Real-time audio Visualizer engine with shared WASAPI process-exclusion loopback, rustfft DSP (24/48/96 log bands, beat/BPM), adaptive-FPS binary Channel streaming, and 6 scenes including a WebGL2 Aurora shader and album-art color extraction.",
        "Synced Lyrics engine for Spotify and any GSMTC player powered by LRCLIB (plus optional Musixmatch with your own API key), full LRC/karaoke parser, 1000-track offline LRU cache, Lyric Strip below the compact bar, and click-to-seek Lyrics tab.",
        "Bilingual (English & Persian) Visualizer & Lyrics Studio settings with live scene preview thumbnails, privacy consent toggle, and structured tracing logs.",
      ],
      fa: [
        "موتور ویژوالایزر صوتی زنده با ضبط WASAPI loopback مشترک، پردازش FFT با rustfft و ۶ صحنه (شامل شیدر WebGL2 شفق، میله‌های آینه‌ای، حلقه شعاعی، روبان نکسورا، ذرات بیس و مینی‌بار فشرده) با استخراج رنگ از کاور آلبوم.",
        "موتور متن هماهنگ آهنگ (Lyrics) برای اسپاتیفای و همه پخش‌کننده‌های ویندوز با منبع LRCLIB، پارسر کامل LRC/کارائوکه، کش آفلاین ۱۰۰۰ آهنگ، نوار لیریکس زیر بار فشرده و تب Lyrics با قابلیت کلیک برای seek.",
        "بخش تنظیمات دوزبانه ویژوالایزر و لیریکس در NEXORA Studio همراه با پیش‌نمایش زنده صحنه‌ها، کنترل حریم خصوصی و لاگ ساختاریافته tracing.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "2.0.1",
    date: "2026-11-29",
    title: {
      en: "NEXORA 2.0.1 — Hover Animations Removed",
      fa: "نکسورا ۲.۰.۱ — حذف انیمیشن‌های هاور",
    },
    features: {
      en: [],
      fa: [],
    },
    fixes: {
      en: [
        "Removed all Dynamic Island theme hover animations (sheen sweep, glow pulse, and hover lift/scale transforms) and button hover scale/translate motion for a calmer, steadier desktop experience.",
      ],
      fa: [
        "تمام انیمیشن‌های هاور داینامیک آیلند (درخشش، پالس نور، جابه‌جایی و بزرگ‌نمایی) و افکت‌های حرکتی هاور روی دکمه‌ها برای تجربه‌ای آرام‌تر و ثابت‌تر حذف شد.",
      ],
    },
  },
  {
    version: "2.0.0",
    date: "2026-11-29",
    title: {
      en: "NEXORA 2.0 — Adaptive Desktop Control Environment",
      fa: "نکسورا ۲.۰ — محیط کنترل هوشمند و ماژولار دسکتاپ",
    },
    features: {
      en: [
        "New Precision Minimalism Design System with 6 themes (Liquid Glass, Midnight, Graphite, Pure Black, Aurora, Minimal) and unified motion standards.",
        "Dynamic Island 2.0 with 7 adaptive states (Compact, Expanded, Media, System, Gaming/Focus, Notification, Custom) backed by native fullscreen/game detection and extended GPU VRAM, temperature, and battery telemetry.",
        "Modular Widget Engine (13 real widgets incl. Focus Timer & Quick Notes) with drag-and-drop reordering, S/M/L resizing, and cross-window persistence.",
        "Redesigned 5-view NEXORA Workspace (Overview, Widgets, Media, Controls, Activity) and 11-section NEXORA Studio with Visual Layout Editor, Widget Library, Adaptive Rules Engine, Profiles (Export/Import), and redesigned System Tray.",
      ],
      fa: [
        "سیستم طراحی جدید با ۶ تم یکپارچه (Liquid Glass، Midnight، Graphite، Pure Black، Aurora و تم روشن Minimal) و انیمیشن‌های استاندارد.",
        "داینامیک آیلند ۲.۰ با ۷ حالت هوشمند (Compact، Expanded، Media، System، Focus/Gaming، Notification و Custom) همراه با تشخیص تمام‌صفحه/بازی و آمار VRAM، دمای GPU و باتری.",
        "موتور ویجت‌های ماژولار (۱۳ ویجت واقعی شامل تایمر تمرکز و یادداشت سریع) با درگ‌اند‌دراپ و تغییر اندازه S/M/L.",
        "فضای کاری ۵بخشی NEXORA Workspace، محیط مدیریتی ۱۱بخشی NEXORA Studio با ویرایشگر بصری چیدمان، موتور قوانین تطبیقی، پروفایل‌ها و منوی جدید System Tray.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "0.2.32",
    date: "2026-11-27",
    title: {
      en: "Clean Borderless Settings in Liquid Glass Theme",
      fa: "حذف کادرهای اضافی از پنجره تنظیمات در تم Liquid Glass",
    },
    features: {
      en: [],
      fa: [],
    },
    fixes: {
      en: [
        "Removed cramped inset box frames around Settings rows and buttons in Liquid Glass while keeping the transparent Dynamic Island glass styling intact.",
      ],
      fa: [
        "حذف کادرهای اضافی دور ردیف‌ها و دکمه‌های پنجره تنظیمات در تم Liquid Glass، بدون تغییر در ظاهر شیشه‌ای و شفاف خود داینامیک آیلند.",
      ],
    },
  },
  {
    version: "0.2.31",
    date: "2026-11-27",
    title: {
      en: "Truly Transparent Clear Liquid Glass & Optional Desktop Refraction (Beta)",
      fa: "تم Liquid Glass کاملاً شفاف بدون فیل و حالت اختیاری شکست نور والپیپر (بتا)",
    },
    features: {
      en: [
        "Removed all purple/gradient/album-art fills and backdrop blur from Liquid Glass so the real Windows desktop and windows show cleanly through (0.02 alpha, 0px blur, edge-only rim highlights, and rim-only transparent round buttons).",
        "Added optional Liquid Glass Style setting: Clear (default) or Clear + Desktop refraction (beta), which reads the Windows desktop wallpaper and applies bezel-ring optical refraction while keeping the center 100% see-through.",
      ],
      fa: [
        "حذف کامل گرادینت، هاله بنفش، پس‌زمینه کاور آلبوم و بلور از Liquid Glass تا دسکتاپ و پنجره‌های واقعی ویندوز کاملاً شفاف دیده شوند (شفافیت ۹۸٪، بلور ۰px، فقط نور لبه و دکمه‌های دایره‌ای بدون پس‌زمینه).",
        "افزودن تنظیم اختیاری سبک Liquid Glass: حالت شفاف (پیش‌فرض) یا شکست نور والپیپر دسکتاپ (بتا) فقط در حاشیه آیلند.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "0.2.30",
    date: "2026-11-27",
    title: {
      en: "Real Refractive Liquid Glass Theme & Quality Modes",
      fa: "تم واقعی Liquid Glass با شکست نور اپتیکال و تنظیمات کیفیت",
    },
    features: {
      en: [
        "Implemented a reusable LiquidGlass SDF convex-bezel refraction component with cached per-size displacement maps, 3-channel RGB chromatic aberration, clear glass interior, and crisp specular rim/highlights.",
        "Added an internal refractable media/ambient/stats layer inside the island so glass buttons, engine toggles, and stat cards bend real colors and album art inside WebView2.",
        "Added Liquid Glass Quality setting (High / Medium / Low) in Settings → Island Style with automatic fallback on high GPU load or frame drops and prefers-reduced-motion support.",
      ],
      fa: [
        "پیاده‌سازی کامپوننت اختصاصی LiquidGlass با نقشه شکست نور SDF کش‌شده بر اساس ابعاد، پاشش رنگی RGB روی لبه‌ها، شیشه شفاف کریستالی و حاشیه درخشان Specular.",
        "افزودن لایه پس‌زمینه داخلی (کاور آلبوم، گرادینت هوشمند هم‌رنگ رسانه و نمودار زنده سیستم) تا دکمه‌های شیشه‌ای و کارت‌های آمار واقعاً نور و رنگ را بشکنند.",
        "افزودن تنظیم کیفیت Liquid Glass (بالا / متوسط / پایین) با افت کیفیت خودکار در فشار GPU و پشتیبانی از prefers-reduced-motion.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "0.2.29",
    date: "2026-11-27",
    title: {
      en: "Liquid Glass Theme Updated to Custom Frosted Design System",
      fa: "به‌روزرسانی تم Liquid Glass دقیقاً مطابق CSS اختصاصی پروژه",
    },
    features: {
      en: [
        "Ported the exact Liquid Glass / Glassmorphism palette, 20px frosted blur, crisp white inset rim, plum ambient shadow, diagonal hover light sweep, and crimson accent from the custom design system.",
      ],
      fa: [
        "اعمال دقیق استایل شیشه‌ای (شفافیت سفید ۲۶٪، بلور ۲۰px، حاشیه سفید، سایه نرم، عبور نور مورب هنگام هاور و رنگ تاکیدی زرشکی) دقیقاً مطابق فایل CSS اختصاصی پروژه.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "0.2.28",
    date: "2026-11-27",
    title: {
      en: "True Optical Refractive Liquid Glass Theme",
      fa: "بازنویسی کامل تم Liquid Glass با شکست نور اپتیکال واقعی",
    },
    features: {
      en: [
        "Rewrote the Liquid Glass theme with real optical rim refraction (SVG feDisplacementMap convex-bezel lens), subtle RGB chromatic dispersion on the curved edges, crystal-clear center optics, specular prism rim, and live mouse-following glass glare.",
      ],
      fa: [
        "بازنویسی کامل تم Liquid Glass با شکست نور اپتیکال واقعی روی لبه‌ها (نقشه جابه‌جایی عدسی محدب SVG)، انعکاس منشوری RGB در حاشیه شیشه، شفافیت کریستالی مرکز و درخشش زنده همگام با حرکت ماوس.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "0.2.27",
    date: "2026-11-25",
    title: {
      en: "Logo-Only Island, Open Apps Carousel (Taskbar & Tray), Hardware Icons & Per-Engine Customization",
      fa: "داینامیک آیلند مینیمال، کروسل برنامه‌های باز (تسک‌بار و Tray)، آیکون سخت‌افزار و شخصی‌سازی دکمه‌ها",
    },
    features: {
      en: [
        "Simplified the Dynamic Island brand area to show only the Nexora logo without app title or theme text.",
        "Updated the apps strip to show only currently open Taskbar and System Tray apps in a smooth left/right scrollable carousel (with arrows, mouse-wheel scroll, and click-to-restore for tray apps).",
        "Added individual customization toggles in Settings → Island Style for every Dynamic Island section and each engine button separately (Local Engine, Online Translation Engine, and Live Dubbing Engine).",
        "Added crisp SVG hardware logos for CPU, RAM, and GPU in both the compact island and expanded Stats panel.",
      ],
      fa: [
        "حذف متن اسم برنامه و نام تم از بخش برند داینامیک آیلند برای نمایش مینیمال فقط با لوگو.",
        "نمایش فقط برنامه‌های باز (تسک‌بار و سینی سیستم / Tray) در یک کروسل روان با قابلیت اسکرول چپ و راست و بازگردانی مستقیم برنامه‌های Tray با کلیک.",
        "افزودن تنظیمات شخصی‌سازی کامل دکمه‌های داینامیک آیلند (از جمله فعال/غیرفعال کردن جداگانه دکمه هر موتور: آفلاین، آنلاین و دوبله زنده).",
        "تعریف آیکون‌های اختصاصی برای CPU، RAM و GPU در نوار فشرده و پنل آمار.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "0.2.26",
    date: "2026-11-25",
    title: {
      en: "Custom Persian Pronunciation (G2P / Ezafe) & Offline Male/Female Voice Cloning",
      fa: "موتور تلفظ اختصاصی فارسی (کسره اضافه و اعداد) و تقلید صدای آفلاین مرد و زن",
    },
    features: {
      en: [
        "Added a custom pure-Rust Persian pronunciation engine (Ezafe hints, natural number/currency/percentage expansion, and YouTube/gaming/tech transliteration) before TTS.",
        "Added Offline Voice Cloning Studio with separate Male and Female 6-second microphone recording, acoustic pitch/timbre extraction, Test Voice, and automatic dual-voice series dubbing.",
      ],
      fa: [
        "افزودن موتور اختصاصی تلفظ فارسی در Rust (کسره اضافه هوشمند، تبدیل اعداد و مبالغ دلاری/درصدی به حروف و تلفظ صحیح اصطلاحات یوتیوب و گیمینگ).",
        "افزودن استودیوی تقلید صدای آفلاین با ضبط ۶ ثانیه‌ای جداگانه برای صدای مرد و زن، استخراج فرکانس و رنگ صدا، تست فوری و استفاده در دوبله خودکار سریال‌ها.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "0.2.25",
    date: "2026-11-25",
    title: {
      en: "Auto Male/Female Series Dubbing & Long-Sentence Clause Splitting",
      fa: "تشخیص خودکار صدای زن و مرد در دوبله (سریال و یوتیوب) و تقسیم هوشمند جملات بلند",
    },
    features: {
      en: [
        "Added offline music-resilient Male/Female speaker detection (voice-band YIN F0 + hysteresis) for automatic dual-voice dubbing in TV series, YouTube, and games.",
        "Added separate Male and Female voice selectors and live detected-speaker badge inside Settings → Engines → Live Dubbing.",
        "Upgraded Nexora-MT to split long multi-sentence lecture and YouTube utterances on sentence boundaries without truncating.",
      ],
      fa: [
        "افزودن تشخیص آفلاین و مقاوم به موسیقی متن برای صدای زن و مرد در دوبله زنده سریال‌ها، ویدیوهای یوتیوب و بازی‌ها.",
        "افزودن انتخاب جداگانه صدای مرد و زن و نمایش زنده جنسیت گوینده در کارت موتور دوبله.",
        "ارتقای Nexora-MT برای تقسیم خودکار جملات بلند سخنرانی و یوتیوب بدون قطع شدن وسط جمله.",
      ],
    },
    fixes: {
      en: [],
      fa: [],
    },
  },
  {
    version: "0.2.24",
    date: "2026-11-25",
    title: {
      en: "Stacked 2-Line Subtitles, Saved CSS Presets, Dubbing Fix & Accurate Update Notes",
      fa: "زیرنویس دوخطی استریم/گیم، پریست‌های CSS سفارشی، رفع کرش دوبله و اصلاح پنجره تغییرات آپدیت",
    },
    features: {
      en: [
        "Redesigned live subtitles into a clean 2-tier stacked pill: previous line slides up into a dimmer top pill while the active line completes word-by-word below.",
        "Added named Custom Subtitle CSS Presets so you can save, switch, and delete your own subtitle styles anytime.",
      ],
      fa: [
        "بازطراحی زیرنویس به سبک دوخطی گیم/استریم: جمله قبلی به کپسول کم‌رنگ بالایی می‌رود و جمله جدید کلمه‌به‌کلمه در کپسول اصلی پایین کامل می‌شود.",
        "افزودن قابلیت ذخیره CSS سفارشی با نام دلخواه (پریست) برای انتخاب سریع یا حذف در هر زمان.",
      ],
    },
    fixes: {
      en: [
        "Fixed Piper TTS crashing on the Persian Amir voice by automatically sanitizing multi-codepoint phoneme keys in .onnx.json.",
        "Fixed the What's New modal showing the current/previous version when an update is available — it now shows the new version's actual changelog.",
      ],
      fa: [
        "رفع کامل کرش موتور دوبله روی صدای فارسی امیر (خطای aɪ is not a single codepoint) با پاک‌سازی خودکار فایل کانفیگ صوتی.",
        "رفع نمایش تغییرات نسخه قبلی/فعلی هنگام آپدیت؛ پنجره تغییرات حالا دقیقاً تغییرات نسخه جدید آماده نصب را نمایش می‌دهد.",
      ],
    },
  },
  {
    version: "0.2.23",
    date: "2026-11-25",
    title: {
      en: "Nexora-Voice v1 Fixes, Flicker-Free Subtitles & Reliable Island Auto-Collapse",
      fa: "بازنویسی و رفع باگ‌های موتور دوبله، زیرنویس کلمه‌به‌کلمه و جمع شدن داینامیک آیلند",
    },
    features: {
      en: [
        "Added dedicated System Audio / Specific Window selector and per-voice download status directly inside the Live Dubbing card.",
        "Added debounced live Custom Subtitle CSS editing with instant Apply & Preview.",
      ],
      fa: [
        "افزودن انتخابگر اختصاصی کل سیستم / پنجره خاص و وضعیت نصب جداگانه هر صدا داخل کارت موتور دوبله.",
        "بهینه‌سازی ادیتور زنده CSS سفارشی زیرنویس با ذخیره بهینه و پیش‌نمایش فوری.",
      ],
    },
    fixes: {
      en: [
        "Fixed Piper TTS execution on Windows (working directory + --espeak_data), added fallback system loopback, prevented sending English text to Persian TTS, and surfaced errors cleanly.",
        "Fixed word-by-word subtitles rewriting from word 1 on minor Whisper edits by using punctuation-insensitive overlap tracking and stable keys.",
        "Fixed Dynamic Island staying open after leaving the hot-zone or switching apps by adding hot-zone leave re-arming and an inactivity watchdog.",
        "Added backend 4-second silence clearing so old translations never flash after a pause.",
      ],
      fa: [
        "رفع خطای اجرای Piper در ویندوز (تنظیم مسیر کاری و espeak-ng-data)، جلوگیری از ارسال متن انگلیسی به صدای فارسی و نمایش خطاها.",
        "رفع بازنویسی از اول جمله‌ها در زیرنویس با تشخیص ادامه جمله و کلیدهای پایدار بدون چشمک زدن.",
        "رفع جمع نشدن داینامیک آیلند پس از خروج از لبه بالا یا سوییچ به برنامه‌های دیگر.",
        "پاک‌سازی کامل ترجمه قبلی در بک‌اند پس از ۴ ثانیه سکوت.",
      ],
    },
  },
  {
    version: "0.2.22",
    date: "2026-11-24",
    title: {
      en: "Nexora-Voice v1 Dubbing Foundation, Word-by-Word Subtitles & Custom CSS",
      fa: "پایه موتور دوبله Nexora-Voice v1، زیرنویس کلمه‌به‌کلمه و CSS سفارشی",
    },
    features: {
      en: [
        "Started Nexora-Voice v1: offline Persian live dubbing engine with Piper ONNX neural voices (Amir & Gyro), System/App audio capture, self-echo exclusion, and automatic ISimpleAudioVolume audio ducking.",
        "Upgraded live subtitles to reveal sentences smoothly word-by-word instead of rewriting from the start.",
        "Added 4-second silence auto-fade so subtitles disappear cleanly when playback pauses or ends.",
        "Added live Custom Subtitle CSS customization in Settings → Engines.",
      ],
      fa: [
        "شروع ساخت موتور دوبله آفلاین Nexora-Voice v1 با صداهای طبیعی فارسی (امیر و گیرو)، انتخاب پنجره یا کل سیستم، حذف اکوی خودکار و کاهش خودکار صدای اصلی.",
        "بهبود نمایش زیرنویس به‌صورت کلمه‌به‌کلمه و پیوسته به جای بازنویسی از ابتدا.",
        "محو شدن خودکار زیرنویس پس از ۴ ثانیه سکوت هنگام توقف یا پایان ویدیو.",
        "افزودن قابلیت شخصی‌سازی زنده ظاهر زیرنویس با CSS سفارشی در تنظیمات.",
      ],
    },
    fixes: {
      en: [
        "Fixed the Dynamic Island staying open when idle by scoping hover detection to the pill and stepping down from compact to hidden on timeout or focus loss.",
      ],
      fa: [
        "رفع مشکل جمع نشدن داینامیک آیلند در زمان بیکاری با محدود کردن هاور به خود کپسول و جمع شدن خودکار پس از خروج یا از دست دادن فوکوس.",
      ],
    },
  },
  {
    version: "0.2.21",
    date: "2026-11-24",
    title: {
      en: "Nexora-MT v2 Offline Model (~51 MB, Per-Row INT8)",
      fa: "انتشار مدل آفلاین Nexora-MT v2 (حدود ۵۱ مگابایت، Per-Row INT8)",
    },
    features: {
      en: [
        "Shipped the newly trained Nexora-MT v2 offline English → Persian subtitle model (55M params, 6 enc / 4 dec, 24k BPE, Per-Row INT8, ~50.8 MB) with SHA-256 verification.",
        "Added automatic cleanup of legacy nexora-mt-en-fa-v1.nxmt files when installing or removing v2.",
      ],
      fa: [
        "انتشار مدل جدید و آموزش‌دیده Nexora-MT v2 برای ترجمه آفلاین انگلیسی به فارسی (۵۵ میلیون پارامتر، کوانتایزیشن سطری Per-Row INT8، حدود ۵۱ مگابایت) با تایید SHA-256.",
        "پاک‌سازی خودکار فایل قدیمی nexora-mt-en-fa-v1.nxmt هنگام نصب یا حذف نسخه v2 برای آزادسازی فضای دیسک.",
      ],
    },
    fixes: {
      en: [
        "Patched RMSNorm to compute variance in FP32 inside the Colab training notebook to prevent FP16 overflow on T4 GPUs.",
      ],
      fa: [
        "اصلاح محاسبه واریانس RMSNorm به FP32 در نوت‌بوک آموزش Colab برای جلوگیری از خطای سرریز FP16 روی GPUهای T4.",
      ],
    },
  },
  {
    version: "0.2.20",
    date: "2026-11-22",
    title: {
      en: "Beam Search Decoding, .nxmt v2 (Per-Row INT8) Engine & One-Click Model Updates",
      fa: "دیکودینگ Beam Search، پشتیبانی موتور از .nxmt v2 (کوانتایزیشن سطری) و دکمه آپدیت مدل",
    },
    features: {
      en: [
        "Upgraded Nexora-MT pure-Rust decoder to Beam Search (beam=3) with length penalty and 3-gram repetition blocking for smoother Persian subtitles.",
        "Added native .nxmt v2 (Per-Row INT8) format support and the Nexora-MT v2 multi-corpus Colab training notebook.",
        "Added a real one-click Update Model button for the offline translation model with automatic hot-reload.",
      ],
      fa: [
        "ارتقای موتور بومی Nexora-MT به Beam Search (beam=3) با جریمه تکرار ۳-گرام برای ترجمه‌های روان‌تر و دستوری‌تر فارسی.",
        "افزودن پشتیبانی کامل از فرمت .nxmt v2 (کوانتایزیشن سطری Per-Row INT8) و نوت‌بوک آموزش Nexora-MT v2 در Colab.",
        "افزودن دکمه واقعی «آپدیت مدل» برای مدل ترجمه آفلاین با بارگذاری مجدد خودکار بدون نیاز به ریستارت برنامه.",
      ],
    },
    fixes: {
      en: [
        "Invalidated the resident Nexora-MT RAM cache immediately when updating or removing the offline model.",
      ],
      fa: [
        "پاک‌سازی خودکار کش حافظه مدل Nexora-MT بلافاصله پس از آپدیت یا حذف مدل آفلاین.",
      ],
    },
  },
  {
    version: "0.2.19",
    date: "2026-11-22",
    title: {
      en: "Real-Time Local Translation Fix, Separate Collapsible Engines, Island Engines Tab & 5s Auto-Collapse",
      fa: "ترجمه لحظه‌ای واقعی موتور محلی، جداسازی و بازوبسته‌شدن موتورها، تب Engines جزیره و جمع‌شدن ۵ ثانیه‌ای",
    },
    features: {
      en: [
        "Split Local Offline Translate and Online Live Translate into two independent collapsible cards in Settings → Engines.",
        "Added a conditional Engines tab to the Dynamic Island (shown only when at least one engine is downloaded).",
        "Restored Google Translate (Free, no API key) alongside Google Cloud Translation v2 and Gemini 2.5 Flash-Lite.",
        "Changed all 7 theme hover animations to play once smoothly instead of looping, and added 5-second inactivity auto-collapse.",
      ],
      fa: [
        "جداسازی کامل موتور ترجمه آفلاین محلی و موتور ترجمه آنلاین در دو کارت مستقل و قابل باز و بسته شدن در تنظیمات.",
        "افزودن تب «موتورها» به داینامیک آیلند (فقط زمانی که حداقل یک موتور دانلود شده باشد).",
        "بازگرداندن حالت Google Translate رایگان (بدون کلید API) در کنار Google Cloud و Gemini.",
        "اجرای نرم و یک‌باره انیمیشن‌های هاور هر ۷ تم به‌جای تکرار مداوم، و جمع‌شدن خودکار جزیره پس از ۵ ثانیه بدون کلیک یا هاور.",
      ],
    },
    fixes: {
      en: [
        "Fixed live subtitles getting stuck on 'Translating...' during continuous speech and parallelized Nexora-MT v1 CPU decoding for instant real-time output.",
      ],
      fa: [
        "رفع کامل گیر کردن زیرنویس محلی و آنلاین روی «در حال ترجمه...» در گفتار پیوسته و چندترد کردن موتور Nexora-MT v1 برای ترجمه در لحظه.",
      ],
    },
  },
  {
    version: "0.2.18",
    date: "2026-11-22",
    title: {
      en: "Nexora-MT v1 — Pure-Rust Offline English → Persian Subtitle Translator",
      fa: "موتور ترجمه آفلاین اختصاصی Nexora-MT v1 (انگلیسی به فارسی، بدون اینترنت)",
    },
    features: {
      en: [
        "Added native pure-Rust inference engine for Nexora-MT v1 (.nxmt) with ByteLevel BPE, INT8 quantization, and incremental KV-cache.",
        "Added one-click SHA-256 verified download, test, and remove controls for nexora-mt-en-fa-v1.nxmt (~27 MB) inside Settings → Engines.",
      ],
      fa: [
        "افزودن موتور بومی خالص Rust برای اجرای مدل اختصاصی Nexora-MT v1 با توکنایزر ByteLevel BPE، وزن‌های INT8 و KV-Cache پرسرعت روی CPU.",
        "افزودن دانلود یک‌کلیکی با تایید SHA-256، دکمه تست و حذف برای مدل آفلاین nexora-mt-en-fa-v1.nxmt (حدود ۲۷ مگابایت) در تنظیمات موتورها.",
      ],
    },
    fixes: {
      en: [
        "Activated the Local offline translation provider using the resident Nexora-MT v1 engine.",
      ],
      fa: [
        "فعال‌سازی کامل پروایدر ترجمه آفلاین محلی با بارگذاری مقیم مدل Nexora-MT v1 در حافظه.",
      ],
    },
  },
  {
    version: "0.2.17",
    date: "2026-11-22",
    title: {
      en: "Official Live Translate Architecture, Adaptive Whisper VAD & Bold Theme Animations",
      fa: "معماری رسمی ترجمه زنده، مدل‌های انتخابی Whisper، ذخیره امن کلید API و انیمیشن‌های متمایز تم‌ها",
    },
    features: {
      en: [
        "Upgraded all 7 Dynamic Island theme entrance and hover animations with bold, unmistakable per-theme motion and sheen/halo effects.",
        "Added official Google Cloud Translation v2 and Gemini 2.5 Flash-Lite providers with secure Windows Credential Manager key storage and Test Connection.",
        "Added selectable SHA-256-verified Whisper models (tiny.en, base.en, tiny, large-v3-turbo-q5_0), adaptive noise-floor VAD, and hallucination/repetition filtering.",
        "Added live partial subtitle rendering with stability gating, latest-wins cancellation, bounded cache, and explicit offline/failed status badges.",
      ],
      fa: [
        "بازطراحی انیمیشن‌های ظاهر شدن و هاور هر ۷ تم داینامیک آیلند با افکت‌های متمایز و کاملاً قابل مشاهده (شاین شیشه‌ای، هاله نئون، موج شفق قطبی و...).",
        "جایگزینی endpointهای غیررسمی با API رسمی Google Cloud Translation v2 و Gemini 2.5 Flash-Lite همراه با ذخیره امن کلید در Windows Credential Manager و دکمه تست اتصال.",
        "افزودن مدل‌های قابل انتخاب Whisper (tiny.en، base.en، tiny، large-v3-turbo-q5_0) با تایید SHA-256، دروازه VAD تطبیقی و فیلتر توهم و تکرار.",
        "نمایش فوری متن اصلی زیرنویس با پایدارسازی، لغو درخواست‌های قدیمی (latest-wins)، کش نرمال‌شده و نمایشگر واضح وضعیت آفلاین/خطا.",
      ],
    },
    fixes: {
      en: [
        "Removed unofficial Google/MyMemory endpoints and fake Chrome User-Agent headers.",
        "Stopped silently masking failed/offline translations as original text and fixed identical proper-noun outputs being treated as errors.",
      ],
      fa: [
        "حذف کامل endpointهای غیررسمی Google و MyMemory و هدرهای جعلی مرورگر.",
        "رفع نمایش بی‌صدای متن اصلی به‌جای ترجمه در زمان آفلاین یا خطا، و پذیرش صحیح ترجمه اسامی خاص یکسان با ورودی.",
      ],
    },
  },
  {
    version: "0.2.16",
    date: "2026-11-22",
    title: {
      en: "Live Theme Sync, Theme Animations & Verified Live Translate Digests",
      fa: "همگام‌سازی لحظه‌ای تم، انیمیشن‌های اختصاصی هر تم و فعال‌سازی مجدد دانلود موتور ترجمه",
    },
    features: {
      en: [
        "Added 7 signature theme-specific entrance and hover animations for the Dynamic Island (Liquid Glass, Neon Glass, Aurora, Sunset, Midnight, Forest, Obsidian).",
        "Added live bidirectional theme synchronization between the Dynamic Island and the Settings window.",
        "Pinned ggml-tiny.bin to its verified HuggingFace commit and configured real SHA-256 digests for whisper-bin-x64.zip and ggml-tiny.bin.",
      ],
      fa: [
        "افزودن ۷ انیمیشن اختصاصی برای ظاهر شدن و هاور داینامیک آیلند متناسب با هر تم (Liquid Glass، Neon Glass، Aurora، Sunset، Midnight، Forest و Obsidian).",
        "همگام‌سازی لحظه‌ای و دوطرفه تم بین داینامیک آیلند و پنجره Settings بدون نیاز به انتخاب دستی مجدد.",
        "ثبت هش‌های واقعی SHA-256 و commit پین‌شده برای موتور Live Translate جهت دانلود امن و بدون خطا.",
      ],
    },
    fixes: {
      en: [
        "Fixed Live Translate download refusing with unconfigured TODO SHA-256 digest.",
        "Fixed the Settings window staying on the old theme when switching themes from the Dynamic Island.",
      ],
      fa: [
        "رفع خطای SHA-256 digest is not configured هنگام دانلود موتور ترجمه زنده.",
        "رفع مشکل هماهنگ نشدن تم پنجره Settings هنگام تغییر تم از داخل داینامیک آیلند.",
      ],
    },
  },
  {
    version: "0.2.15",
    date: "2026-11-22",
    title: {
      en: "NSIS Pre-Install Hook & Deterministic Update Exit",
      fa: "رفع ریشه‌ای خطای Failed to kill Nexora در نصاب و آپدیتر",
    },
    features: {
      en: [
        "Added a verified NSIS_HOOK_PREINSTALL hook (src-tauri/windows/hooks.nsh) that runs before Tauri's CheckIfAppIsRunning to cleanly close any lingering nexora.exe and whisper-server.exe processes.",
        "Added a deterministic, diagnostics-logged pre-exit sequence (restore taskbar -> stop watchdog with 2 s timeout -> synchronously kill whisper-server -> exit).",
      ],
      fa: [
        "افزودن هوک رسمی NSIS_HOOK_PREINSTALL (فایل hooks.nsh) پیش از مرحله CheckIfAppIsRunning برای بستن تمیز هرگونه پروسه باقیمانده nexora.exe و whisper-server.exe.",
        "افزودن ترتیب خروج منظم و ثبت لاگ مرحله‌به‌مرحله در diagnostics.log (ابتدا بازیابی taskbar، سپس توقف watchdog با تایم‌اوت ۲ ثانیه و بستن هم‌زمان whisper-server).",
      ],
    },
    fixes: {
      en: [
        "Fixed 'Failed to kill Nexora. Please close it first then try again' during in-app updates and manual over-the-top NSIS installs.",
        "Ensured whisper-server.exe is killed synchronously on update exit and tray quit.",
      ],
      fa: [
        "رفع ریشه‌ای خطای «Failed to kill Nexora. Please close it first then try again» هنگام آپدیت داخل برنامه یا نصب مستقیم روی نسخه در حال اجرا.",
        "تضمین بسته شدن هم‌زمان و بدون جا ماندن whisper-server.exe هنگام آپدیت و خروج از Tray.",
      ],
    },
  },
  {
    version: "0.2.14",
    date: "2026-11-22",
    title: {
      en: "Security & QA Hardening Release",
      fa: "نسخه مقاوم‌سازی امنیتی و پایداری (نتایج ممیزی QA)",
    },
    features: {
      en: [
        "Added opt-in Online Translation privacy setting (off by default — local transcription only until user consents).",
        "Added Windows single-instance Named Mutex guard, click-through heartbeat safety net, and DPI ScaleFactorChanged re-anchoring.",
        "Separated minimal display-only capability for the subtitle window and restricted privileged commands to main/settings.",
      ],
      fa: [
        "افزودن تنظیم حریم خصوصی «ترجمه آنلاین» (پیش‌فرض خاموش — فقط رونویسی محلی تا زمان رضایت کاربر).",
        "افزودن قفل تک‌نمونه ویندوز (Named Mutex)، شبکه ایمنی Heartbeat برای Click-Through و تنظیم خودکار موقعیت هنگام تغییر DPI.",
        "جداسازی مجوزهای پنجره زیرنویس و محدود کردن دستورات حساس به پنجره‌های main و settings.",
      ],
    },
    fixes: {
      en: [
        "Hardened launch_pinned_app with strict allowlist validation, configured CSP/devCsp, added fail-closed SHA-256 & ZIP-bomb limits, and wrapped extern callbacks in catch_unwind.",
        "Ensured clean shutdown restores taskbar first, stops Whisper, and unregisters global shortcuts; clamped numeric settings and removed unused i18n keys.",
      ],
      fa: [
        "ایمن‌سازی launch_pinned_app با لیست سفید، فعال‌سازی CSP، افزودن تایید SHA-256 و محدودیت ضد ZIP-Bomb و محافظت catch_unwind در کالبک‌های unsafe.",
        "خروج تمیز با بستن Whisper و آزادسازی شورتکات جهانی، محدودسازی بازه تنظیمات عددی و به‌روزرسانی مستندات.",
      ],
    },
  },
  {
    version: "0.2.13",
    date: "2026-11-22",
    title: {
      en: "What's New Version Sync Fix & Local Engine Cleanup",
      fa: "اصلاح پنجره تغییرات نسخه جدید و پاکسازی مدل محلی قبلی",
    },
    features: {
      en: [
        "Removed the temporary Qwen2.5 + llama-server offline translator card to prepare for Nexora's own lightweight Nexora-MT v1 engine.",
        "Kept clean engine settings gating so un-downloaded engine controls stay hidden until installation finishes.",
      ],
      fa: [
        "حذف کامل مدل موقت Qwen2.5 و llama-server برای آماده‌سازی بستر مدل اختصاصی و سبک Nexora-MT v1.",
        "حفظ مخفی‌سازی تنظیمات موتورهای دانلودنشده تا پیش از تکمیل نصب.",
      ],
    },
    fixes: {
      en: [
        "Fixed the What's New modal always showing v0.2.5 by properly populating all release entries from v0.2.6 through v0.2.13 at the top of RELEASE_NOTES.",
      ],
      fa: [
        "رفع کامل مشکل ثابت ماندن پنجره تغییرات روی نسخه 0.2.5 با به‌روزرسانی صحیح لیست یادداشت‌های انتشار تا نسخه 0.2.13.",
      ],
    },
  },
  {
    version: "0.2.12",
    date: "2026-11-22",
    title: {
      en: "Official Tauri v2 Signed Update Engine",
      fa: "بازنویسی موتور آپدیت با پلاگین رسمی Tauri v2 (معماری ReChat)",
    },
    features: {
      en: [
        "Adopted the official signed Tauri v2 @tauri-apps/plugin-updater flow with minisign verification and NSIS currentUser passive install.",
        "Added an automatic startup update check toggle and confirmation dialog with release notes.",
      ],
      fa: [
        "بازنویسی کامل موتور آپدیت با پلاگین رسمی امضاشده Tauri v2 و نصب passive بدون نیاز به ادمین (currentUser).",
        "افزودن تیک بررسی خودکار آپدیت هنگام اجرا و پنجره تایید همراه با متن تغییرات.",
      ],
    },
    fixes: {
      en: [
        "Fixed in-app updates failing to apply in v0.2.10 and ensured Live Translate shuts down cleanly before updating.",
      ],
      fa: [
        "رفع خطای نصب نشدن آپدیت در نسخه 0.2.10 و بستن تمیز موتور زیرنویس پیش از شروع نصب.",
      ],
    },
  },
  {
    version: "0.2.10",
    date: "2026-11-22",
    title: {
      en: "Multi-Provider Rate-Safe Live Translation",
      fa: "ترجمه زنده پایدار با ۳ سرویس‌دهنده پشتیبان",
    },
    features: {
      en: [
        "Added a 3-provider translation fallback chain (Google gtx → Google clients5 → MyMemory) with browser User-Agent and rate-limit pacing.",
      ],
      fa: [
        "افزودن زنجیره ۳ سرویس‌دهنده ترجمه پشتیبان خودکار برای جلوگیری از قطع شدن ترجمه.",
      ],
    },
    fixes: {
      en: [
        "Fixed Live Subtitles showing untranslated dialogue when rapid polling triggered HTTP 429 rate limits.",
      ],
      fa: [
        "رفع نمایش متن اصلی بدون ترجمه ناشی از محدودیت درخواست (HTTP 429).",
      ],
    },
  },
  {
    version: "0.2.9",
    date: "2026-11-21",
    title: {
      en: "Real-Time Word-by-Word Streaming Subtitles",
      fa: "ترجمه و نمایش زنده کلمه‌به‌کلمه زیرنویس",
    },
    features: {
      en: [
        "Switched Live Translate to rolling-window word-by-word streaming (250 ms snapshots, Latest-Only slots, and Whisper --audio-ctx 256).",
      ],
      fa: [
        "تغییر موتور زیرنویس به استریم کلمه‌به‌کلمه زنده با اسنپ‌شات ۲۵۰ میلی‌ثانیه‌ای و حذف صف تاخیر.",
      ],
    },
    fixes: {
      en: [
        "Eliminated waiting for the end of each sentence before displaying live subtitles.",
      ],
      fa: [
        "حذف انتظار تا پایان جمله پیش از نمایش زیرنویس زنده.",
      ],
    },
  },
  {
    version: "0.2.5",
    date: "2026-11-21",
    title: {
      en: "What's New & Release Notes Experience",
      fa: "پنجره تغییرات نسخه جدید و یادداشت‌های انتشار",
    },
    features: {
      en: [
        "Added a sleek post-update What's New modal that automatically showcases new features and bug fixes right after updating Nexora.",
        "Added a 'What's New' button in Settings → Updates so you can review release highlights anytime in English or Persian.",
        "Automated structured release notes publishing in CHANGELOG.md and GitHub Releases for every new version tag.",
      ],
      fa: [
        "افزودن پنجره شیشه‌ای «تغییرات نسخه جدید» که بلافاصله بعد از هر آپدیت به‌صورت خودکار باز می‌شود و ویژگی‌ها و رفع باگ‌ها را نمایش می‌دهد.",
        "افزودن دکمه «تغییرات این نسخه» در بخش Settings → Updates برای مشاهده تاریخچه تغییرات در هر زمان.",
        "انتشار خودکار لیست منظم تغییرات و باگ‌های رفع‌شده در CHANGELOG.md و هر ریلیز گیت‌هاب.",
      ],
    },
    fixes: {
      en: [
        "Fixed Start Live Subtitles UI freeze (Not Responding) by making the backend window creation asynchronous.",
        "Fixed Windows NSIS auto-updater exit timing so updates install cleanly without closing prematurely.",
        "Switched Live Translate downloads and ZIP extraction to native Rust (reqwest + zip) with smooth 0–100% progress and zero console flashes.",
      ],
      fa: [
        "رفع هنگ و Not Responding هنگام زدن دکمه شروع زیرنویس زنده با تبدیل دستور ساخت پنجره به async.",
        "اصلاح زمان خروج موتور آپدیت روی ویندوز برای نصب روان اینستالر NSIS.",
        "تبدیل کامل دانلود و اکسترکت موتور ترجمه به کد بومی Rust با نوار پیشرفت واقعی و بدون باز شدن پنجره CMD.",
      ],
    },
  },
  {
    version: "0.2.4",
    date: "2026-11-21",
    title: {
      en: "Live Translate Stability & Auto-Updater Polish",
      fa: "پایداری ترجمه زنده و بهینه‌سازی موتور آپدیت",
    },
    features: {
      en: [
        "Optional downloadable Live Translate engine in the new Settings → Engines hub with custom shortcuts and updates.",
        "Theme-adaptive SVG icons for Notifications, Settings, and Live Subtitles across all 7 themes.",
        "Merged Appearance themes into Island Style and added a Minimize button to the Settings window.",
      ],
      fa: [
        "موتور قابل دانلود ترجمه زنده در تب جدید Engines با قابلیت آپدیت و تعیین میانبر اختصاصی.",
        "آیکون‌های SVG هماهنگ با تم برای نوتیفیکیشن، تنظیمات و زیرنویس در هر ۷ تم.",
        "ادغام بخش Appearance در Island Style و افزودن دکمه Minimize به پنجره Settings.",
      ],
    },
    fixes: {
      en: [
        "Eliminated side clipping when scaling the Dynamic Island up to 115%.",
        "Disabled hover-at-top-edge auto-open so the island opens only via top handle click or hotkey.",
        "Eliminated startup default-theme flash by applying saved theme synchronously before first paint.",
      ],
      fa: [
        "رفع بریدگی لبه‌ها هنگام بزرگ کردن اندازه داینامیک آیلند تا ۱۱۵٪.",
        "غیرفعال شدن باز شدن ناخواسته با بردن موس به بالای صفحه (باز شدن فقط با کلیک یا شورتکات).",
        "حذف تاخیر و پرش تم پیش‌فرض هنگام اجرای برنامه.",
      ],
    },
  },
];

export function latestReleaseNote(version?: string | null): ReleaseEntry {
  if (version) {
    const clean = version.replace(/^v/i, "");
    const exact = RELEASE_NOTES.find((r) => r.version === clean);
    if (exact) return exact;
  }
  return RELEASE_NOTES[0];
}

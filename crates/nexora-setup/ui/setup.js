const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const win = window.__TAURI__.window.getCurrentWindow();

const I18N = {
  en: {
    badgeInstall: "FRESH INSTALL",
    badgeInstalled: "ALREADY INSTALLED",
    badgeUpdate: "UPDATE AVAILABLE",
    badgeUninstall: "UNINSTALL",
    badgeWorking: "IN PROGRESS",
    badgeDone: "COMPLETED",
    titleInstall: "Install Nexora",
    descInstall: "Adaptive Dynamic Island desktop companion for Windows 10/11. Installs per-user with no administrator prompt.",
    titleInstalled: "Nexora is already installed",
    descInstalled: (v) => `Version v${v} is already installed on this account. You can repair files or uninstall Nexora.`,
    titleUpdate: (from, to) => `Update Nexora v${from} → v${to}`,
    descUpdate: "Verified sealed update package. Running Nexora windows will be closed safely and relaunched when finished.",
    titleUninstall: "Uninstall Nexora",
    descUninstall: "Remove Nexora binaries, shortcuts, and file associations from your user profile.",
    titleDone: "All Set!",
    descDoneInstall: "Nexora has been installed and verified.",
    descDoneUninstall: "Nexora has been cleanly removed.",
    dir: "Install Folder",
    browse: "Browse",
    needed: (mb) => `Space needed: ${mb} MB`,
    free: (gb) => `Available: ${gb} GB`,
    startMenu: "Start Menu shortcut",
    desktop: "Desktop shortcut",
    autostart: "Start with Windows",
    launch: "Open Nexora when done",
    removeData: "Also remove my settings and local app data",
    btnInstall: "Install Now",
    btnUpdate: "Update Now",
    btnRepair: "Repair",
    btnUninstall: "Uninstall",
    btnClose: "Close",
    btnCancel: "Cancel",
  },
  fa: {
    badgeInstall: "نصب جدید",
    badgeInstalled: "از قبل نصب است",
    badgeUpdate: "به‌روزرسانی آماده",
    badgeUninstall: "حذف برنامه",
    badgeWorking: "در حال اجرا",
    badgeDone: "انجام شد",
    titleInstall: "نصب Nexora",
    descInstall: "نرم‌افزار سریع و سبک ترسیم دیاگرام شبکه و سیستم. نصب برای کاربر فعلی بدون نیاز به دسترسی ادمین.",
    titleInstalled: "Nexora از قبل نصب است",
    descInstalled: (v) => `نسخه v${v} روی سیستم شما نصب است. می‌توانید فایل‌ها را تعمیر (Repair) یا برنامه را حذف کنید.`,
    titleUpdate: (from, to) => `به‌روزرسانی Nexora از v${from} به v${to}`,
    descUpdate: "بسته آپدیت مُهرشده و تأییدشده است. برنامه به شکل ایمن بسته، جایگزین و مجدداً اجرا می‌شود.",
    titleUninstall: "حذف Nexora",
    descUninstall: "حذف فایل‌های برنامه، میانبرها و ارتباط فایل‌های .nexora از حساب کاربری شما.",
    titleDone: "عملیات با موفقیت انجام شد!",
    descDoneInstall: "برنامه Nexora با موفقیت نصب و صحت‌سنجی شد.",
    descDoneUninstall: "برنامه Nexora به‌طور کامل حذف شد.",
    dir: "مسیر نصب",
    browse: "انتخاب پوشه",
    needed: (mb) => `فضای مورد نیاز: ${mb} مگابایت`,
    free: (gb) => `فضای خالی: ${gb} گیگابایت`,
    startMenu: "میانبر منوی استارت",
    desktop: "میانبر دسکتاپ",
    autostart: "اجرا همراه با ویندوز",
    launch: "اجرای Nexora پس از اتمام",
    removeData: "حذف تنظیمات و داده‌های کاربری من",
    btnInstall: "شروع نصب",
    btnUpdate: "شروع به‌روزرسانی",
    btnRepair: "تعمیر نصب",
    btnUninstall: "حذف برنامه",
    btnClose: "بستن",
    btnCancel: "انصراف",
  },
};

let lang = (navigator.language || "").toLowerCase().startsWith("fa") ? "fa" : "en";
let ctx = null;
let phase = "ready"; // 'ready' | 'working' | 'done'

const $ = (id) => document.getElementById(id);

function setLang(l) {
  lang = l === "fa" ? "fa" : "en";
  document.documentElement.lang = lang;
  document.documentElement.dir = lang === "fa" ? "rtl" : "ltr";
  $("btnLang").textContent = lang === "fa" ? "English" : "فارسی";
  if (ctx) render();
}

function setProgress(pct, step) {
  $("progFill").style.width = `${pct}%`;
  $("progPct").textContent = `${pct}%`;
  $("progStep").textContent = step;
  const offset = 565 - (565 * Math.min(100, Math.max(0, pct))) / 100;
  $("ringProgress").style.strokeDashoffset = String(offset);
}

function render() {
  const s = I18N[lang];
  $("footerVer").textContent = `v${ctx.bundled_version}`;
  $("footerArch").textContent = `${ctx.arch} • Per-User`;
  $("lblDir").textContent = s.dir;
  $("btnBrowse").textContent = s.browse;
  $("lblStartMenu").textContent = s.startMenu;
  $("lblDesktop").textContent = s.desktop;
  $("lblAutostart").textContent = s.autostart;
  $("lblLaunch").textContent = s.launch;
  $("lblRemoveData").textContent = s.removeData;
  $("lblNeeded").textContent = s.needed((ctx.required_bytes / (1024 * 1024)).toFixed(1));
  $("lblFree").textContent = s.free((ctx.free_bytes / (1024 * 1024 * 1024)).toFixed(1));

  $("installForm").classList.add("hidden");
  $("uninstallForm").classList.add("hidden");
  $("progressArea").classList.add("hidden");
  $("logoStage").classList.remove("done");

  const actions = $("actionsBar");
  actions.innerHTML = "";

  if (phase === "working") {
    $("logoStage").classList.remove("idle");
    $("statusBadge").textContent = s.badgeWorking;
    $("progressArea").classList.remove("hidden");
    return;
  }

  if (phase === "done") {
    $("logoStage").classList.remove("idle");
    $("logoStage").classList.add("done");
    $("statusBadge").textContent = s.badgeDone;
    $("mainTitle").textContent = s.titleDone;
    $("mainDesc").textContent = ctx.mode === "Uninstall" ? s.descDoneUninstall : s.descDoneInstall;
    actions.innerHTML = `<button class="btn btn-primary" id="actClose">${s.btnClose}</button>`;
    $("actClose").onclick = () => win.close();
    return;
  }

  if (ctx.mode === "Install") {
    $("statusBadge").textContent = s.badgeInstall;
    $("mainTitle").textContent = s.titleInstall;
    $("mainDesc").textContent = s.descInstall;
    $("installForm").classList.remove("hidden");
    actions.innerHTML = `
      <button class="btn btn-secondary" id="actCancel">${s.btnCancel}</button>
      <button class="btn btn-primary" id="actInstall">${s.btnInstall}</button>`;
    $("actCancel").onclick = () => win.close();
    $("actInstall").onclick = () => startInstall(false);
  } else if (ctx.mode === "Update") {
    $("statusBadge").textContent = s.badgeUpdate;
    $("mainTitle").textContent = s.titleUpdate(ctx.installed_version || "1.5.0", ctx.bundled_version);
    $("mainDesc").textContent = s.descUpdate;
    actions.innerHTML = `
      <button class="btn btn-secondary" id="actCancel">${s.btnCancel}</button>
      <button class="btn btn-primary" id="actUpdate">${s.btnUpdate}</button>`;
    $("actCancel").onclick = () => win.close();
    $("actUpdate").onclick = () => startInstall(true);
  } else if (ctx.mode === "Installed") {
    $("statusBadge").textContent = s.badgeInstalled;
    $("mainTitle").textContent = s.titleInstalled;
    $("mainDesc").textContent = s.descInstalled(ctx.installed_version || ctx.bundled_version);
    actions.innerHTML = `
      <button class="btn btn-danger" id="actGoUninstall">${s.btnUninstall}</button>
      <button class="btn btn-primary" id="actRepair">${s.btnRepair}</button>`;
    $("actGoUninstall").onclick = () => { ctx.mode = "Uninstall"; render(); };
    $("actRepair").onclick = () => startInstall(false);
  } else if (ctx.mode === "Uninstall") {
    $("statusBadge").textContent = s.badgeUninstall;
    $("mainTitle").textContent = s.titleUninstall;
    $("mainDesc").textContent = s.descUninstall;
    $("uninstallForm").classList.remove("hidden");
    actions.innerHTML = `
      <button class="btn btn-secondary" id="actCancel">${s.btnCancel}</button>
      <button class="btn btn-danger" id="actUninstall">${s.btnUninstall}</button>`;
    $("actCancel").onclick = () => win.close();
    $("actUninstall").onclick = startUninstall;
  }
}

async function startInstall(isUpdate) {
  $("errorBox").classList.add("hidden");
  phase = "working";
  render();
  try {
    await invoke("run_install", {
      installDir: $("inputDir").value || ctx.install_dir,
      startMenuShortcut: $("chkStartMenu").checked,
      desktopShortcut: $("chkDesktop").checked,
      autostart: $("chkAutostart").checked,
      launchAfter: isUpdate ? true : $("chkLaunch").checked,
    });
    phase = "done";
    render();
    if (isUpdate) setTimeout(() => win.close(), 1200);
  } catch (err) {
    phase = "ready";
    render();
    $("errorBox").textContent = String(err);
    $("errorBox").classList.remove("hidden");
  }
}

async function startUninstall() {
  $("errorBox").classList.add("hidden");
  phase = "working";
  render();
  try {
    await invoke("run_uninstall", {
      installDir: ctx.install_dir,
      removeUserData: $("chkRemoveData").checked,
    });
    phase = "done";
    render();
  } catch (err) {
    phase = "ready";
    render();
    $("errorBox").textContent = String(err);
    $("errorBox").classList.remove("hidden");
  }
}

async function boot() {
  $("btnMin").onclick = () => win.minimize();
  $("btnClose").onclick = () => win.close();
  $("btnLang").onclick = () => setLang(lang === "fa" ? "en" : "fa");
  $("btnBrowse").onclick = async () => {
    const picked = await invoke("pick_install_dir", { current: $("inputDir").value });
    if (picked) {
      $("inputDir").value = picked;
      ctx.install_dir = picked;
      ctx.free_bytes = await invoke("check_disk_space", { path: picked });
      render();
    }
  };

  await listen("setup://progress", (e) => {
    setProgress(e.payload.percent, e.payload.step);
  });

  ctx = await invoke("get_setup_context");
  $("inputDir").value = ctx.install_dir;
  $("chkDesktop").checked = ctx.default_desktop;
  $("chkAutostart").checked = ctx.default_autostart;
  setLang(lang);
}

boot();

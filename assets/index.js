/**
 * @typedef {object} PathItem
 * @property {"Dir"|"SymlinkDir"|"File"|"SymlinkFile"} path_type
 * @property {string} name
 * @property {number} mtime
 * @property {number} size
 * @property {boolean} allow_upload
 * @property {boolean} allow_delete
 * @property {boolean} readonly_descendant
 * @property {string} [owner]
 */

/**
 * @typedef {object} DATA
 * @property {string} href
 * @property {string} uri_prefix
 * @property {"Index" | "Edit" | "View"} kind
 * @property {PathItem[]} paths
 * @property {boolean} allow_upload
 * @property {boolean} allow_delete
 * @property {boolean} allow_search
 * @property {boolean} allow_archive
 * @property {boolean} auth
 * @property {string} user
 * @property {boolean} admin
 * @property {boolean} dir_exists
 * @property {string} editable
 */

var DUFS_MAX_UPLOADINGS = 1;

/**
 * @type {DATA} DATA
 */
var DATA;

/**
 * @type {string}
 */
var DIR_EMPTY_NOTE;

/**
 * @type {PARAMS}
 * @typedef {object} PARAMS
 * @property {string} q
 * @property {string} sort
 * @property {string} order
 */
const PARAMS = Object.fromEntries(new URLSearchParams(window.location.search).entries());

const IFRAME_FORMATS = [
  ".pdf",
  ".jpg", ".jpeg", ".png", ".gif", ".bmp", ".svg",
  ".mp4", ".mov", ".avi", ".wmv", ".flv", ".webm",
  ".mp3", ".ogg", ".wav", ".m4a",
];

const MAX_SUBPATHS_COUNT = 1000;

const ICONS = {
  dir: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg>`,
  symlinkFile: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="m9 17 3-3-3-3"/><path d="M12 14H8"/></svg>`,
  symlinkDir: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/><path d="m9 16 3-3-3-3"/><path d="M12 13H8"/></svg>`,
  file: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/></svg>`,
  download: `<svg width="16" height="16" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/></g></svg>`,
  link: `<svg width="16" height="16" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path fill="none" d="M9 17H7A5 5 0 0 1 7 7h2"/><path fill="none" d="M15 7h2a5 5 0 1 1 0 10h-2"/><path fill="none" d="M8 12h8"/></svg>`,
  move: `<svg width="16" height="16" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 7.5V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H20a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-1.5"/><path d="M2 13h10"/><path d="m5 10-3 3 3 3"/></g></svg>`,
  rename: `<svg width="16" height="16" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"/></g></svg>`,
  delete: `<svg width="16" height="16" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18"/><path d="M8 6V4h8v2"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M10 11v6"/><path d="M14 11v6"/></g></svg>`,
  view: `<svg width="16" height="16" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/></g></svg>`,
  folder: `<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/></g></svg>`,
  search: `<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></g></svg>`,
  filter: `<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 5h16l-6 7v5l-4 2v-7Z"/></g></svg>`,
  warning: `<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10.3 3.7 2.2 18a2 2 0 0 0 1.7 3h16.2a2 2 0 0 0 1.7-3L13.7 3.7a2 2 0 0 0-3.4 0Z"/><path d="M12 9v4"/><path d="M12 17h.01"/></g></svg>`,
  more: `<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="5" cy="12" r="1.7"/><circle cx="12" cy="12" r="1.7"/><circle cx="19" cy="12" r="1.7"/></svg>`,
}

/**
 * @type Map<string, Uploader>
 */
const failUploaders = new Map();

/**
 * @type Element
 */
let $pathsTable;
/**
 * @type Element
 */
let $pathsTableHead;
/**
 * @type Element
 */
let $pathsTableBody;
/**
 * @type Element
 */
let $uploadersTable;
/**
 * @type Element
 */
let $emptyFolder;
/**
 * @type Element
 */
let $editor;
/**
 * @type Element
 */
let $loginBtn;
/**
 * @type Element
 */
let $logoutBtn;
/**
 * @type Element
 */
let $userName;

let editorDirty = false;
let sessionRedirecting = false;
let currentView = "list";

// Prevent leaving while an upload or unsaved editor change is in progress.
const beforeUnloadHandler = (event) => {
  if (editorDirty || Uploader.queues.length > 0 || Uploader.runnings > 0) {
    event.preventDefault();
    event.returnValue = '';
    return '';
  }
};

async function initialize() {
  const $indexData = document.getElementById('index-data');
  if (!$indexData) {
    alert("数据加载失败，请刷新页面重试");
    return;
  }

  DATA = JSON.parse(decodeBase64($indexData.innerHTML));
  DIR_EMPTY_NOTE = PARAMS.q
    ? '未找到匹配结果'
    : DATA.dir_exists
      ? '空文件夹'
      : DATA.allow_upload
        ? '上传文件后将自动创建此文件夹'
        : '目录不存在或已被删除';

  await ready();
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", initialize, {
    once: true,
  });
} else {
  queueMicrotask(initialize);
}

function applyBranding() {
  const name = (DATA.site_name || "").trim();
  const logo = (DATA.site_logo || "").trim();
  if (name) {
    const $title = document.querySelector(".head-brand .rail-title");
    if ($title) $title.textContent = name;
    const $brand = document.querySelector(".head-brand");
    if ($brand) $brand.setAttribute("aria-label", `${name} 首页`);
    const $caption = document.querySelector(".head-brand .brand-caption");
    if ($caption) $caption.classList.add("hidden");
  }
  if (logo) {
    const $logo = document.querySelector(".head-brand .rail-logo");
    if ($logo) {
      const img = document.createElement("img");
      img.src = logo;
      img.alt = name || "站点 logo";
      img.style.cssText = "width:100%;height:100%;object-fit:contain";
      $logo.replaceChildren(img);
    }
  }
}

async function ready() {
  $pathsTable = document.querySelector(".files-wrap .paths-table");
  $pathsTableHead = document.querySelector(".paths-header thead");
  $pathsTableBody = document.querySelector(".files-wrap .paths-table tbody");
  $uploadersTable = document.querySelector(".uploaders-table");
  $emptyFolder = document.querySelector(".empty-folder");
  $editor = document.querySelector(".editor");
  $loginBtn = document.querySelector(".login-btn");
  $logoutBtn = document.querySelector(".logout-btn");
  $userName = document.querySelector(".user-name");

  window.addEventListener('beforeunload', beforeUnloadHandler);

  applyBranding();
  setupMenus();
  setupRowActionMenus();
  setupItemDialog();
  setupDeleteDialog();
  setupLoginDialog();
  addBreadcrumb(DATA.href, DATA.uri_prefix);
  updateAccessBadge();
  document.querySelector(".file-workspace").classList.toggle("editor-mode", DATA.kind !== "Index");

  if (DATA.kind === "Index") {
    {
      const siteName = (DATA.site_name || "").trim() || "Dufs";
      document.title = DATA.href === "/" ? siteName : `${siteName} - ${DATA.href}`;
    }
    document.querySelector(".index-page").classList.remove("hidden");
    await setupIndexPage();
  } else {
    {
      const siteName = (DATA.site_name || "").trim() || "Dufs";
      document.title = `${siteName} - ${DATA.kind === "Edit" ? "编辑" : "查看"} ${DATA.href}`;
    }
    document.querySelector(".editor-page").classList.remove("hidden");
    await setupEditorPage();
  }
  try {
    const message = sessionStorage.getItem("dufs:toast");
    if (message) {
      sessionStorage.removeItem("dufs:toast");
      showToast(message);
    }
  } catch {}
}

class Uploader {
  /**
   *
   * @param {File} file
   * @param {string[]} pathParts
   */
  constructor(file, pathParts) {
    /**
     * @type Element
     */
    this.$status = null;
    /**
     * @type Element
     */
    this.$size = null;
    /**
     * @type Element
     */
    this.$percent = null;
    /**
     * @type Element
     */
    this.$speed = null;
    /**
     * @type Element
     */
    this.$eta = null;
    // speed ring buffer, mirrors curl's progress meter (6 records, one per
    // second, giving a 5-second window) so the displayed speed stays stable
    this.startTime = 0;
    this.speedRecords = 0;
    this.speedAmounts = [];
    this.speedTimes = [];
    this.currentSpeed = 0;
    this.uploadOffset = 0;
    this.loadedBytes = 0;
    this.uiState = "queued";
    this.lastUptime = 0;
    this.name = [...pathParts, file.name].join("/");
    this.idx = Uploader.globalIdx++;
    this.file = file;
    this.url = newUrl(this.name);
  }

  upload() {
    const { idx, name, url } = this;
    const encodedName = encodedStr(name);
    Uploader.tasks.push(this);
    $uploadersTable.insertAdjacentHTML("beforeend", `
  <tr id="upload${idx}" class="uploader">
    <td class="path cell-icon">
      ${getPathSvg({ name: this.name, path_type: "File" })}
    </td>
    <td class="path cell-name">
      <a href="${url}">${encodedName}</a>
    </td>
    <td class="cell-status" id="uploadStatus${idx}"></td>
    <td class="cell-size" id="uploadSize${idx}"></td>
    <td class="cell-percent" id="uploadPercent${idx}"></td>
    <td class="cell-speed" id="uploadSpeed${idx}"></td>
    <td class="cell-eta" id="uploadEta${idx}"></td>
  </tr>`);
    $uploadersTable.classList.remove("hidden");
    document.querySelector(".uploaders-wrap").classList.remove("hidden");
    document.querySelector(".transfer-slot").classList.remove("hidden");
    $emptyFolder.classList.add("hidden");
    this.$status = document.getElementById(`uploadStatus${idx}`);
    this.$percent = document.getElementById(`uploadPercent${idx}`);
    this.$size = document.getElementById(`uploadSize${idx}`);
    this.$speed = document.getElementById(`uploadSpeed${idx}`);
    this.$eta = document.getElementById(`uploadEta${idx}`);
    this.$status.textContent = "-";
    this.$percent.textContent = formatPercent(0);
    this.$size.textContent = formatUploadSize(0, this.file.size);
    this.$status.addEventListener("click", e => {
      const nodeId = e.target.id;
      const matches = /^retry(\d+)$/.exec(nodeId);
      if (matches) {
        const id = parseInt(matches[1]);
        let uploader = failUploaders.get(id);
        if (uploader) uploader.retry();
      }
    });
    Uploader.queues.push(this);
    updateTransferPanel();
    Uploader.runQueue();
  }

  ajax() {
    const { url } = this;

    this.uiState = "uploading";
    this.loadedBytes = this.uploadOffset;
    this.startTime = Date.now();
    this.lastUptime = this.startTime;
    this.speedRecords = 1;
    this.speedAmounts = [0];
    this.speedTimes = [0];
    this.currentSpeed = 0;
    this.$status.textContent = "↑";
    updateTransferPanel();

    const ajax = new XMLHttpRequest();
    ajax.upload.addEventListener("progress", e => this.progress(e), false);
    ajax.addEventListener("load", () => {
      if (ajax.status >= 200 && ajax.status < 300) {
        this.complete();
        return;
      }
      const code = ajax.getResponseHeader("x-dufs-error-code");
      const reasons = {
        "upload-disabled": "上传功能已禁用",
        "delete-disabled": "不允许覆盖已有文件",
        "readonly-descendant": "目录包含只读内容",
        "forbidden": "当前账号没有上传权限",
        "precondition-failed": "同名文件已存在，未覆盖原文件",
      };
      if (ajax.status === 401) {
        this.fail("登录已过期，请重新登录后重试");
        redirectToLogin();
      } else if (ajax.status === 413) {
        this.fail("文件过大，服务器未接受此次上传");
      } else if (ajax.status >= 500) {
        this.fail("服务暂时不可用，请稍后重试");
      } else {
        this.fail(reasons[code] || ajax.responseText?.trim() || `上传失败（状态码 ${ajax.status}）`);
      }
    });
    ajax.addEventListener("error", () => this.fail("网络连接失败，请检查网络后重试"), false);
    ajax.addEventListener("abort", () => this.fail("上传已取消"), false);
    if (this.uploadOffset > 0) {
      ajax.open("PATCH", url);
      ajax.setRequestHeader("X-Update-Range", "append");
      ajax.send(this.file.slice(this.uploadOffset));
    } else {
      ajax.open("PUT", url);
      ajax.send(this.file);
    }
  }

  async retry() {
    if (this.uiState !== "error") return;
    const { url } = this;
    const retryButton = this.$status.querySelector("button");
    if (retryButton) retryButton.disabled = true;
    try {
      const res = await request(url, { method: "HEAD", allowStatuses: [404] });
      let uploadOffset = 0;
      if (res.status == 200) {
        let value = res.headers.get("content-length");
        uploadOffset = parseInt(value) || 0;
      }
      this.uploadOffset = uploadOffset;
      this.uiState = "queued";
      this.$status.closest("tr")?.querySelector(".upload-error")?.remove();
      Uploader.queues.unshift(this);
      updateTransferPanel();
      Uploader.runQueue();
    } catch (err) {
      if (retryButton) retryButton.disabled = false;
      showToast(`重试失败：${friendlyError(err)}`);
    }
  }

  progress(event) {
    const now = Date.now();
    const uploadedSize = Math.min(this.file.size, event.loaded + this.uploadOffset);
    this.loadedBytes = uploadedSize;
    this.calcSpeed(now - this.startTime, event.loaded);
    if (now - this.lastUptime < 300) {
      updateTransferPanel();
      return;
    }
    this.lastUptime = now;
    const [speedValue, speedUnit] = formatFileSize(this.currentSpeed);
    this.$status.textContent = "↑";
    this.$percent.textContent = formatPercent(this.file.size ? (uploadedSize / this.file.size) * 100 : 100);
    this.$size.textContent = formatUploadSize(uploadedSize, this.file.size);
    this.$speed.textContent = `${speedValue} ${speedUnit}/s`;
    this.$eta.textContent = formatDuration(this.currentSpeed > 0 ? (event.total - event.loaded) / this.currentSpeed : Infinity);
    updateTransferPanel();
  }

  /**
   * Update the smoothed speed using curl's progress meter algorithm: keep a
   * 6-record ring buffer (one record per second, a 5-second window), add a
   * record at most once per second, and average over the buffered window.
   * @param {number} elapsed milliseconds since the transfer started
   * @param {number} amount bytes transferred so far
   */
  calcSpeed(elapsed, amount) {
    const records = 6;
    const iNext = this.speedRecords % records;
    let iLatest = iNext > 0 ? iNext - 1 : records - 1;
    if (elapsed - this.speedTimes[iLatest] < 1000) return;
    this.speedRecords++;
    iLatest = iNext;
    this.speedAmounts[iLatest] = amount;
    this.speedTimes[iLatest] = elapsed;
    const iOldest = this.speedRecords < records ? 0 : (iLatest + 1) % records;
    const duration = this.speedTimes[iLatest] - this.speedTimes[iOldest];
    const delta = this.speedAmounts[iLatest] - this.speedAmounts[iOldest];
    this.currentSpeed = duration > 0 ? delta / duration * 1000 : 0;
  }

  complete() {
    this.uiState = "complete";
    this.loadedBytes = this.file.size;
    this.$status.innerHTML = `<span class="status-ok">✓</span>`;
    this.$percent.textContent = formatPercent(100);
    this.$size.textContent = formatUploadSize(this.file.size, this.file.size);
    this.$speed.textContent = "";
    this.$eta.textContent = "";
    if (DATA.kind === "Index") {
      refreshPaths().catch(err => showToast(`上传已完成，但列表刷新失败：${err.message}`));
    }
    failUploaders.delete(this.idx);
    Uploader.runnings--;
    updateTransferPanel();
    Uploader.runQueue();
  }

  fail(reason = "上传失败，请重试") {
    if (this.uiState !== "uploading") return;
    this.uiState = "error";
    const message = reason || "上传失败，请重试";
    this.$status.innerHTML = `<span class="status-err" aria-hidden="true">✗</span><button type="button" class="retry-btn" id="retry${this.idx}" aria-label="重试上传 ${encodedStr(this.name)}">重试</button>`;
    this.$status.title = message;
    const row = this.$status.closest("tr");
    row.querySelector(".upload-error")?.remove();
    const detail = document.createElement("div");
    detail.className = "upload-error";
    detail.setAttribute("role", "alert");
    detail.textContent = `上传失败：${message}`;
    row.querySelector(".cell-name").append(detail);
    this.$speed.textContent = "";
    this.$eta.textContent = "";
    failUploaders.set(this.idx, this);
    Uploader.runnings = Math.max(0, Uploader.runnings - 1);
    updateTransferPanel();
    Uploader.runQueue();
  }
}

Uploader.globalIdx = 0;

Uploader.runnings = 0;

Uploader.auth = false;

/**
 * @type Uploader[]
 */
Uploader.queues = [];

/**
 * @type Uploader[]
 */
Uploader.tasks = [];


Uploader.runQueue = async () => {
  if (Uploader.runnings >= DUFS_MAX_UPLOADINGS) return;
  if (Uploader.queues.length == 0) return;
  Uploader.runnings++;
  let uploader = Uploader.queues.shift();
  if (!Uploader.auth) {
    Uploader.auth = true;
    try {
      await checkAuth();
    } catch {
      Uploader.auth = false;
    }
  }
  uploader.ajax();
}

function setTransferExpanded(expanded) {
  const panel = document.getElementById("transfer-panel");
  if (!panel) return;
  panel.classList.toggle("expanded", expanded);
  document.getElementById("transfer-detail").hidden = !expanded;
  document.getElementById("transfer-toggle").setAttribute("aria-expanded", String(expanded));
  document.querySelector(".transfer-trigger").setAttribute("aria-expanded", String(expanded));
}

function setupTransferPanel() {
  document.getElementById("transfer-toggle").addEventListener("click", () => {
    const panel = document.getElementById("transfer-panel");
    setTransferExpanded(!panel.classList.contains("expanded"));
  });
  document.querySelector(".transfer-trigger").addEventListener("click", () => {
    const panel = document.getElementById("transfer-panel");
    setTransferExpanded(!panel.classList.contains("expanded"));
  });
  document.getElementById("clear-completed").addEventListener("click", () => {
    const completed = Uploader.tasks.filter(task => task.uiState === "complete");
    completed.forEach(task => document.getElementById(`upload${task.idx}`)?.remove());
    Uploader.tasks = Uploader.tasks.filter(task => task.uiState !== "complete");
    updateTransferPanel();
  });
}

function updateTransferPanel() {
  const panel = document.getElementById("transfer-panel");
  if (!panel) return;
  const tasks = Uploader.tasks;
  const count = tasks.length;
  const completed = tasks.filter(task => task.uiState === "complete").length;
  document.querySelector(".transfer-slot").classList.toggle("hidden", count === 0);
  document.querySelector(".transfer-trigger").classList.toggle("hidden", count === 0);
  panel.classList.toggle("hidden", count === 0);
  document.getElementById("transfer-count").textContent = count;
  document.getElementById("clear-completed").disabled = completed === 0;
  if (!count) {
    setTransferExpanded(false);
    return;
  }

  const pending = tasks.filter(task => task.uiState === "queued" || task.uiState === "uploading");
  const failed = tasks.filter(task => task.uiState === "error");
  const active = pending.find(task => task.uiState === "uploading") || pending[0];
  const percent = active
    ? Math.round(active.file.size ? Math.min(100, active.loadedBytes / active.file.size * 100) : 0)
    : failed.length ? 0 : 100;
  document.getElementById("transfer-title").textContent = pending.length
    ? `正在上传 ${pending.length} 个文件`
    : failed.length ? `${failed.length} 个文件上传失败` : "上传完成";
  document.getElementById("transfer-percent").textContent = `${percent}%`;
  const progress = document.getElementById("summary-progress");
  progress.setAttribute("aria-valuenow", percent);
  progress.firstElementChild.style.width = `${percent}%`;

  let subtitle = `${completed} 个已完成 · ${failed.length} 个失败`;
  if (active) {
    const parts = [formatUploadSize(active.loadedBytes, active.file.size)];
    const speed = active.$speed?.textContent;
    const eta = active.$eta?.textContent;
    if (speed) parts.push(speed);
    if (eta && eta !== "--:--") parts.push(`剩余 ${eta}`);
    if (!speed && active.uiState === "queued") parts.push("等待上传");
    subtitle = parts.join(" · ");
  } else if (failed.length) {
    subtitle = `${failed.length} 个任务可重试 · ${completed} 个已完成`;
  }
  document.getElementById("transfer-subtitle").textContent = subtitle;
}

/**
 * Add breadcrumb
 * @param {string} href
 * @param {string} uri_prefix
 */
function addBreadcrumb(href, uri_prefix, expanded = false) {
  const $breadcrumb = document.querySelector(".breadcrumb");
  $breadcrumb.innerHTML = "";
  $breadcrumb.classList.toggle("expanded", expanded);
  const parts = href === "/" ? [""] : href.replace(/\/+$/, "").split("/");
  const collapsed = !expanded && parts.length > 4;
  const visible = new Set(collapsed ? [0, 1, parts.length - 2, parts.length - 1] : parts.map((_, index) => index));
  let path = uri_prefix;
  for (let i = 0; i < parts.length; i++) {
    const name = parts[i];
    if (i > 0) {
      if (!path.endsWith("/")) path += "/";
      path += encodeURIComponent(name);
    }
    const encodedName = encodedStr(name);
    if (collapsed && !visible.has(i)) continue;
    if (collapsed && i === 1) {
      const more = document.createElement("button");
      more.type = "button";
      more.className = "breadcrumb-more";
      more.textContent = "…";
      more.title = "显示完整路径";
      more.setAttribute("aria-label", "显示完整路径");
      more.addEventListener("click", () => addBreadcrumb(href, uri_prefix, true));
      $breadcrumb.append(more);
    } else if (i === 0) {
      $breadcrumb.insertAdjacentHTML("beforeend", `<a href="${path}" title="根目录"><svg width="16" height="16" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 9 9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/><path d="M9 22V12h6v10"/></g></svg><span>全部文件</span></a>`);
    } else if (i === parts.length - 1) {
      $breadcrumb.insertAdjacentHTML("beforeend", `<b>${encodedName}</b>`);
    } else {
      $breadcrumb.insertAdjacentHTML("beforeend", `<a href="${path}">${encodedName}</a>`);
    }
    if (i !== parts.length - 1) {
      $breadcrumb.insertAdjacentHTML("beforeend", `<span class="separator" aria-hidden="true">›</span>`);
    }
  }
}

function setupViewToggle() {
  // 固定为列表视图，界面不再提供列表/网格切换。
  currentView = "list";
  document.body.classList.add("view-list");
}

function setupKeyboard() {
  document.addEventListener("keydown", e => {
    if (e.key !== "/" || e.ctrlKey || e.metaKey || e.altKey) return;
    const tag = (e.target && e.target.tagName) || "";
    if (tag === "INPUT" || tag === "TEXTAREA") return;
    const $search = document.getElementById("search");
    if (!$search || $search.closest(".searchbar").classList.contains("hidden")) return;
    e.preventDefault();
    $search.focus();
    $search.select();
  });
}

function setupDropHint() {
  if (!DATA.allow_upload) return;
  let depth = 0;
  document.addEventListener("dragenter", e => {
    if (!e.dataTransfer || !Array.from(e.dataTransfer.types || []).includes("Files")) return;
    depth++;
    document.body.classList.add("dragging");
  });
  document.addEventListener("dragover", e => {
    if (e.dataTransfer && Array.from(e.dataTransfer.types || []).includes("Files")) {
      e.preventDefault();
      document.body.classList.add("dragging");
    }
  });
  document.addEventListener("dragleave", () => {
    depth = Math.max(0, depth - 1);
    if (depth === 0) document.body.classList.remove("dragging");
  });
  document.addEventListener("drop", () => {
    depth = 0;
    document.body.classList.remove("dragging");
  });
}

function setupRowActionMenus() {
  document.addEventListener("click", event => {
    const trigger = event.target.closest(".row-more-trigger");
    if (trigger) {
      document.querySelectorAll("details.row-actions-menu[open]").forEach(menu => {
        if (menu !== trigger.parentElement) menu.removeAttribute("open");
      });
      return;
    }
    document.querySelectorAll("details.row-actions-menu[open]").forEach(menu => {
      if (!menu.contains(event.target) || event.target.closest(".row-actions-popover [data-action]")) {
        menu.removeAttribute("open");
      }
    });
  });
  document.addEventListener("keydown", event => {
    if (event.key !== "Escape") return;
    document.querySelectorAll("details.row-actions-menu[open]").forEach(menu => {
      const hadFocus = menu.contains(document.activeElement);
      menu.removeAttribute("open");
      if (hadFocus) menu.querySelector(".row-more-trigger")?.focus();
    });
  });
}

function closeMenus(restoreFocus = false) {
  document.querySelectorAll(".popover").forEach(menu => {
    if (restoreFocus && !menu.hidden && menu.contains(document.activeElement)) {
      document.querySelector(`[aria-controls="${menu.id}"]`)?.focus();
    }
    menu.hidden = true;
  });
  document.querySelectorAll("[aria-controls='account-menu']").forEach(button => {
    button.setAttribute("aria-expanded", "false");
  });
}

function setupMenus() {
  [["account-button", "account-menu"]].forEach(([buttonId, menuId]) => {
    const button = document.getElementById(buttonId);
    const menu = document.getElementById(menuId);
    button.addEventListener("click", () => {
      const shouldOpen = menu.hidden;
      closeMenus();
      if (shouldOpen) {
        menu.hidden = false;
        button.setAttribute("aria-expanded", "true");
        menu.querySelector("[role=\"menuitem\"]")?.focus();
      }
    });
  });
  document.addEventListener("click", event => {
    if (!event.target.closest(".popover, [aria-controls='account-menu']")) closeMenus();
  });
  document.addEventListener("keydown", event => {
    const menu = document.getElementById("account-menu");
    const button = document.getElementById("account-button");
    const items = [...menu.querySelectorAll('[role="menuitem"]:not(.hidden)')];
    if (event.key === "ArrowDown" && document.activeElement === button) {
      event.preventDefault();
      button.click();
      return;
    }
    if (!menu.hidden && ["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key) && items.length) {
      event.preventDefault();
      const current = items.indexOf(document.activeElement);
      const next = event.key === "Home" ? 0 : event.key === "End" ? items.length - 1 : event.key === "ArrowDown" ? (current + 1 + items.length) % items.length : (current - 1 + items.length) % items.length;
      items[next].focus();
      return;
    }
    if (event.key === "Escape") closeMenus(true);
  });
  document.getElementById("toast-close").addEventListener("click", () => {
    document.getElementById("toast").hidden = true;
  });
}

let confirmationResolver = null;
let confirmationRetry = null;
let confirmationKeepOpen = false;
let deleteDialogPending = false;
let toastTimer;

function setDeleteDialogPending(pending) {
  deleteDialogPending = pending;
  const dialog = document.getElementById("delete-dialog");
  const confirm = document.getElementById("delete-confirm");
  dialog.setAttribute("aria-busy", String(pending));
  confirm.disabled = pending;
  document.getElementById("delete-dialog-cancel").disabled = pending;
  document.getElementById("delete-dialog-x").disabled = pending;
  confirm.textContent = pending ? "正在删除…" : (confirm.dataset.idleLabel || "确认删除");
}

function setupDeleteDialog() {
  const dialog = document.getElementById("delete-dialog");
  const close = () => { if (!deleteDialogPending) dialog.close(); };
  document.getElementById("delete-confirm").addEventListener("click", () => {
    if (deleteDialogPending) return;
    const resolve = confirmationResolver;
    const retry = confirmationRetry;
    confirmationResolver = null;
    if (resolve) resolve(true);
    else if (retry) void retry();
    if (!confirmationKeepOpen) close();
  });
  document.getElementById("delete-dialog-cancel").addEventListener("click", close);
  document.getElementById("delete-dialog-x").addEventListener("click", close);
  dialog.addEventListener("cancel", event => { if (deleteDialogPending) event.preventDefault(); });
  dialog.addEventListener("close", () => {
    deleteDialogPending = false;
    confirmationKeepOpen = false;
    confirmationRetry = null;
    if (!document.querySelector("dialog[open]")) document.body.classList.remove("dialog-open");
    const resolve = confirmationResolver;
    confirmationResolver = null;
    if (resolve) resolve(false);
  });
  dialog.addEventListener("click", event => {
    if (event.target !== dialog || deleteDialogPending) return;
    const rect = dialog.getBoundingClientRect();
    const inside = event.clientX >= rect.left && event.clientX <= rect.right && event.clientY >= rect.top && event.clientY <= rect.bottom;
    if (!inside) close();
  });
}

function confirmAction({ title, description, name, path, confirmLabel = "确认删除", keepOpen = false }) {
  const dialog = document.getElementById("delete-dialog");
  return new Promise(resolve => {
    confirmationResolver = resolve;
    confirmationRetry = null;
    confirmationKeepOpen = keepOpen;
    document.getElementById("delete-dialog-title").textContent = title;
    document.getElementById("delete-description").textContent = description;
    document.getElementById("delete-name").textContent = name;
    document.getElementById("delete-path").textContent = path;
    const confirm = document.getElementById("delete-confirm");
    confirm.dataset.idleLabel = confirmLabel;
    document.getElementById("delete-error").classList.remove("visible");
    setDeleteDialogPending(false);
    document.body.classList.add("dialog-open");
    dialog.showModal();
  });
}

function showToast(message) {
  clearTimeout(toastTimer);
  document.getElementById("toast-message").textContent = message;
  document.getElementById("toast").hidden = false;
  toastTimer = setTimeout(() => { document.getElementById("toast").hidden = true; }, 4000);
}

function updateAccessBadge() {
  const badge = document.querySelector(".privacy");
  if (!badge) return;
  if (DATA.kind !== "Index") {
    badge.classList.add("hidden");
    return;
  }
  badge.classList.remove("hidden");
  document.querySelector(".privacy-label").textContent = DATA.auth ? (DATA.user ? "私有目录" : "公开访问") : "公开目录";
}

async function setupIndexPage() {
  if (!PARAMS.sort || !PARAMS.order) {
    const params = new URLSearchParams(PARAMS);
    params.set("sort", PARAMS.sort || "mtime");
    params.set("order", PARAMS.order || "desc");
    location.replace(`${baseUrl()}?${params.toString()}`);
    return;
  }
  document.querySelector(".bottom-bar").classList.remove("hidden");
  setupDropzone();
  setupUploadFile();
  setupNewFolder();
  setupNewFile();

  if (DATA.auth) {
    await setupAuth();
  }

  setupSearch();
  updateDirectoryControls();
  renderPathsTableHead();
  renderPathsTableBody();
  setupDirectorySummary();
  setupListFilters();
  setupDirectoryTree();
  setupViewToggle();
  setupTransferPanel();
  setupKeyboard();
  setupDropHint();

  if (DATA.user) {
    setupDownloadWithToken();
  }
}

/**
 * Render path table thead
 */
function renderPathsTableHead() {
  const headerItems = [
    {
      name: "name",
      props: `colspan="2"`,
      text: "名称",
    },
    {
      name: "mtime",
      props: ``,
      text: "修改时间",
    },
    {
      name: "size",
      props: ``,
      text: "大小",
    }
  ];
  const direction = PARAMS.order === "desc" ? "desc" : "asc";
  $pathsTableHead.innerHTML = `<tr>${headerItems.map(item => {
    const order = PARAMS.sort === item.name && direction === "desc" ? "asc" : "desc";
    const qs = new URLSearchParams({ ...PARAMS, order, sort: item.name }).toString();
    const active = PARAMS.sort === item.name;
    const ariaSort = active ? ` aria-sort="${direction === "desc" ? "descending" : "ascending"}"` : "";
    const icon = active ? (direction === "desc" ? "↓" : "↑") : "↕";
    return `<th class="cell-${item.name}" ${item.props}${ariaSort}><a href="?${qs}">${item.text}<span class="sort-indicator" aria-hidden="true">${icon}</span></a></th>`;
  }).join("\n")}<th class="cell-actions">操作</th></tr>`;
}

/**
 * Render path table tbody
 */
function renderPathsTableBody() {
  const paths = (DATA.paths || []).filter(Boolean);
  $pathsTableBody.replaceChildren();
  document.querySelector(".file-grid")?.replaceChildren();
  $pathsTable.classList.remove("hidden");
  $pathsTable.parentElement?.classList.remove("hidden");
  document.querySelector(".files-head")?.classList.remove("hidden");
  if (paths.length > 0) {
    const showMove =
      (DATA.allow_upload && DATA.allow_delete) ||
      paths.some((p) => p.allow_upload && p.allow_delete);
    const showDelete = DATA.allow_delete || paths.some((p) => p.allow_delete);
    DATA.paths.forEach((file, index) => {
      if (file) addPath(file, index, showMove, showDelete);
    });
  } else {
    renderEmptyFolder(DIR_EMPTY_NOTE);
    $pathsTable.parentElement?.classList.add("hidden");
    document.querySelector(".files-head")?.classList.add("hidden");
  }
}

function renderEmptyFolder(note) {
  const kind = note === "该分类下暂无项目" ? "filter" : PARAMS.q ? "search" : !DATA.dir_exists ? "missing" : "folder";
  const icon = document.createElement("span");
  icon.className = `empty-icon ${kind}`;
  icon.setAttribute("aria-hidden", "true");
  icon.innerHTML = kind === "missing" ? ICONS.warning : ICONS[kind];
  const copy = document.createElement("div");
  copy.className = "empty-copy";
  const title = document.createElement("strong");
  title.className = "empty-title";
  title.textContent = kind === "filter" ? "当前分类没有内容" : kind === "search" ? "没有找到匹配项目" : kind === "missing" ? "这个目录暂时不可用" : "从这里开始整理文件";
  copy.append(title);
  const text = document.createElement("p");
  text.className = "empty-note";
  text.textContent = note;
  copy.append(text);
  if (kind === "filter") {
    const reset = document.createElement("button");
    reset.type = "button";
    reset.className = "empty-action secondary";
    reset.textContent = "查看全部项目";
    reset.addEventListener("click", () => applyCategoryFilter("all"));
    copy.append(reset);
  } else if (kind === "search") {
    const reset = document.createElement("button");
    reset.type = "button";
    reset.className = "empty-action secondary";
    reset.textContent = "清除搜索";
    reset.addEventListener("click", () => document.querySelector(".search-clear")?.click());
    copy.append(reset);
  } else if (kind === "folder" && DATA.allow_upload) {
    const upload = document.createElement("button");
    upload.type = "button";
    upload.className = "empty-action";
    upload.textContent = "上传第一个文件";
    upload.addEventListener("click", () => document.getElementById("file")?.click());
    copy.append(upload);
  }
  $emptyFolder.replaceChildren(icon, copy);
  if (!DATA.dir_exists && !DATA.allow_upload && DATA.href !== "/") {
    const parent = document.createElement("a");
    parent.className = "empty-parent";
    parent.href = new URL("../", baseUrl()).href;
    parent.textContent = "返回上级目录";
    copy.append(parent);
  }
  $emptyFolder.classList.remove("hidden");
}

async function refreshPaths() {
  const params = new URLSearchParams();
  for (const key of ["q", "sort", "order"]) {
    if (PARAMS[key]) params.set(key, PARAMS[key]);
  }
  params.set("json", "");
  const res = await request(`${baseUrl()}?${params.toString()}`);
  const data = await res.json();
  DATA.paths = Array.isArray(data) ? data : (data.paths || []);
  $pathsTableBody.innerHTML = "";
  const grid = document.querySelector(".file-grid");
  if (grid) grid.innerHTML = "";
  renderPathsTableBody();
  setupDirectorySummary();
  applyCategoryFilter(currentFilter);
}

/**
 * Render an action button that the current account cannot use.
 * @param {string} icon
 * @param {string} title
 */
function disabledAction(icon, title, action) {
  return `<span class="action-btn disabled" data-action="${action}" role="button" tabindex="0" title="${title}" aria-label="${title}" aria-disabled="true">${icon}</span>`;
}

/**
 * Explain why an entry cannot be modified by the current account.
 * @param {PathItem} file
 */
function deniedReason(file) {
  if (!ownsItem(file)) return "只能操作自己上传/新建的内容";
  return file.readonly_descendant ? "目录包含只读内容" : "条目为只读";
}

/**
 * 普通用户只能删除、移动、重命名自己上传/新建的内容；管理员不受限。
 * @param {PathItem} file
 */
function ownsItem(file) {
  if (!DATA.auth || !DATA.user || DATA.admin) return true;
  return Boolean(file.owner) && file.owner === DATA.user;
}

/**
 * Add pathitem
 * @param {PathItem} file
 * @param {number} index
 * @param {boolean} showMove
 * @param {boolean} showDelete
 */
function buildActions(file, index, showMove, showDelete, withIds) {
  const isDir = file.path_type.endsWith("Dir");
  const encodedName = encodedStr(file.name);
  let url = newUrl(file.name);
  if (isDir) url += "/";
  let actionDownload = "";
  let actionCopyLink = "";
  let actionMove = "";
  let actionRename = "";
  let actionDelete = "";
  let actionView = "";
  if (isDir) {
    if (DATA.allow_archive) {
      actionDownload = `<div class="action-btn" data-action="download"><a class="dlwt" href="${url}?zip" title="下载文件夹（ZIP 压缩包）" aria-label="打包下载 ${encodedName}" download>${ICONS.download}</a></div>`;
      actionCopyLink = `<button type="button" class="action-btn copy-link" data-action="copy" onclick="copyDownloadLink(${index})" title="复制下载链接（ZIP 压缩包）" aria-label="复制 ${encodedName} 的下载链接">${ICONS.link}</button>`;
    }
  } else {
    actionDownload = `<div class="action-btn" data-action="download"><a class="dlwt" href="${url}" title="下载文件" aria-label="下载 ${encodedName}" download>${ICONS.download}</a></div>`;
    actionCopyLink = `<button type="button" class="action-btn copy-link" data-action="copy" onclick="copyDownloadLink(${index})" title="复制下载链接" aria-label="复制 ${encodedName} 的下载链接">${ICONS.link}</button>`;
  }
  const owned = ownsItem(file);
  const canMove = file.allow_upload && file.allow_delete && owned;
  if (showMove) {
    actionMove = canMove
      ? `<button type="button" onclick="movePath(${index})" class="action-btn" data-action="move"${withIds ? ` id="moveBtn${index}"` : ""} title="移动" aria-label="移动 ${encodedName}">${ICONS.move}</button>`
      : disabledAction(ICONS.move, `无法移动：${deniedReason(file)}`, "move");
    actionRename = canMove
      ? `<button type="button" onclick="renamePath(${index})" class="action-btn" data-action="rename"${withIds ? ` id="renameBtn${index}"` : ""} title="重命名" aria-label="重命名 ${encodedName}">${ICONS.rename}</button>`
      : disabledAction(ICONS.rename, `无法重命名：${deniedReason(file)}`, "rename");
  }
  if (showDelete) {
    actionDelete = file.allow_delete && owned
      ? `<button type="button" onclick="deletePath(${index})" class="action-btn delete-action" data-action="delete"${withIds ? ` id="deleteBtn${index}"` : ""} title="删除" aria-label="删除 ${encodedName}">${ICONS.delete}</button>`
      : disabledAction(ICONS.delete, `无法删除：${deniedReason(file)}`, "delete");
  }
  if (!canMove && !isDir) {
    actionView = `<a class="action-btn" data-action="view" title="查看文件" aria-label="查看 ${encodedName}" target="_blank" href="${url}?view">${ICONS.view}</a>`;
  }
  return { url, isDir, html: `${actionCopyLink}${actionDownload}${actionView}${actionMove}${actionRename}${actionDelete}` };
}

function pathTypeLabel(file, isDir) {
  if (isDir) return `${formatDirSize(file.size).trim()} · 文件夹`;
  const labels = { image: "图片", video: "视频", audio: "音频", archive: "压缩包", code: "代码 / 配置", pdf: "PDF 文档", word: "Word 文档", excel: "表格", ppt: "演示文稿", text: "文本文件" };
  return labels[getFileIconType(file.name)] || "文件";
}

function addPath(file, index, showMove, showDelete) {
  const encodedName = encodedStr(file.name);
  const category = getPathCategory(file);
  const { url, isDir, html: actions } = buildActions(file, index, showMove, showDelete, true);
  const mobileActions = buildActions(file, index, showMove, showDelete, false).html;
  const sizeDisplay = isDir ? "—" : formatFileSize(file.size).join(" ");
  const primaryUrl = isDir ? url : `${url}?view`;
  const primaryAttributes = `title="${encodedName}" ${isDir ? "" : `target="_blank" rel="noopener noreferrer"`}`;

  if (currentView === "grid") {
    const $grid = document.querySelector(".file-grid");
    if (!$grid) return;
    $grid.insertAdjacentHTML("beforeend", `
<article class="file-card" id="addPathCard${index}" data-cat="${category}">
  <a class="card-preview" href="${primaryUrl}" ${primaryAttributes} aria-label="打开 ${encodedName}">
    <span class="card-icon">${getPathSvg(file)}</span>
    <span class="card-type">${pathTypeLabel(file, isDir)}</span>
  </a>
  <a class="card-name" href="${primaryUrl}" ${primaryAttributes} title="${encodedName}">${encodedName}</a>
  <div class="card-meta"><span>${sizeDisplay}</span><span>${formatMtime(file.mtime)}</span></div>
  <div class="card-actions">${actions}</div>
</article>`);
    return;
  }

  $pathsTableBody.insertAdjacentHTML("beforeend", `
<tr id="addPath${index}" data-cat="${category}">
  <td class="path cell-icon">
    ${getPathSvg(file)}
  </td>
  <td class="path cell-name">
    <a href="${primaryUrl}" ${primaryAttributes}><span>${encodedName}</span><small>${pathTypeLabel(file, isDir)}</small></a>
  </td>
  <td class="cell-mtime">${formatMtime(file.mtime)}</td>
  <td class="cell-size">${sizeDisplay}</td>
  <td class="cell-actions"><div class="row-actions-full">${actions}</div><details class="row-actions-menu"><summary class="action-btn row-more-trigger" title="更多操作" aria-label="更多操作 ${encodedName}">${ICONS.more}</summary><div class="row-actions-popover" role="group" aria-label="文件操作">${mobileActions}</div></details></td>
</tr>`);
}

function setupDropzone() {
  ["drag", "dragstart", "dragend", "dragover", "dragenter", "dragleave", "drop"].forEach(name => {
    document.addEventListener(name, e => {
      e.preventDefault();
      e.stopPropagation();
    });
  });
  document.addEventListener("drop", async e => {
    if (!DATA.allow_upload) {
      showToast("当前目录为只读，无法上传文件");
      return;
    }
    if (!e.dataTransfer.items[0].webkitGetAsEntry) {
      const files = Array.from(e.dataTransfer.files).filter(v => v.size > 0);
      for (const file of files) {
        new Uploader(file, []).upload();
      }
    } else {
      const entries = [];
      const len = e.dataTransfer.items.length;
      for (let i = 0; i < len; i++) {
        entries.push(e.dataTransfer.items[i].webkitGetAsEntry());
      }
      addFileEntries(entries, []);
    }
  });
}

function showAuthenticatedUser(user) {
  if (!user) return;
  DATA.user = user;
  $loginBtn.classList.add("hidden");
  $logoutBtn.classList.remove("hidden");
  $userName.textContent = user;
  document.querySelector(".account-wrap").classList.remove("hidden");
  document.querySelector(".account-display-name").textContent = user;
  document.getElementById("user-avatar").textContent = user.trim().charAt(0).toUpperCase() || "U";
  if (DATA.admin) document.querySelector(".admin-entry").classList.remove("hidden");
  if (!$logoutBtn.dataset.bound) {
    $logoutBtn.addEventListener("click", logout);
    $logoutBtn.dataset.bound = "true";
  }
  updateAccessBadge();
  setupDownloadWithToken();
}

async function setupAuth() {
  if (DATA.user) {
    showAuthenticatedUser(DATA.user);
  } else {
    $loginBtn.classList.remove("hidden");
    $loginBtn.addEventListener("click", () => openLoginDialog());
  }
}

let loginDialogPending = false;

/**
 * 打开登录弹窗；message 用于会话过期等提示场景
 */
function openLoginDialog(message) {
  const dialog = document.getElementById("login-dialog");
  if (!dialog || dialog.open || loginDialogPending) return;
  const $error = document.getElementById("login-error");
  if (message) {
    $error.textContent = message;
    $error.classList.add("visible");
  } else {
    $error.classList.remove("visible");
  }
  document.getElementById("login-password").value = "";
  document.body.classList.add("dialog-open");
  dialog.showModal();
  requestAnimationFrame(() => document.getElementById("login-username").focus());
}

function setupLoginDialog() {
  const dialog = document.getElementById("login-dialog");
  if (!dialog) return;
  const form = document.getElementById("login-form");
  const $username = document.getElementById("login-username");
  const $password = document.getElementById("login-password");
  const $error = document.getElementById("login-error");
  const $submit = document.getElementById("login-submit");
  const $cancel = document.getElementById("login-cancel");
  const $close = document.getElementById("login-dialog-x");

  const setPending = pending => {
    loginDialogPending = pending;
    form.setAttribute("aria-busy", String(pending));
    $username.disabled = pending;
    $password.disabled = pending;
    $cancel.disabled = pending;
    $close.disabled = pending;
    $submit.disabled = pending;
    $submit.textContent = pending ? "登录中…" : "登录";
  };
  const fail = message => {
    $error.textContent = message;
    $error.classList.add("visible");
  };
  const close = () => { if (!loginDialogPending) dialog.close(); };
  $cancel.addEventListener("click", close);
  $close.addEventListener("click", close);
  dialog.addEventListener("cancel", event => { if (loginDialogPending) event.preventDefault(); });
  dialog.addEventListener("click", event => { if (event.target === dialog) close(); });
  dialog.addEventListener("close", () => {
    sessionRedirecting = false;
    if (!document.querySelector("dialog[open]")) document.body.classList.remove("dialog-open");
  });
  form.addEventListener("submit", async event => {
    event.preventDefault();
    if (loginDialogPending) return;
    const username = $username.value.trim();
    const password = $password.value;
    if (!username || !password) {
      fail("请输入用户名和密码");
      return;
    }
    $error.classList.remove("visible");
    setPending(true);
    try {
      const res = await fetch(`${DATA.uri_prefix}__dufs_login__`, {
        method: "POST",
        headers: { "content-type": "application/x-www-form-urlencoded" },
        body: new URLSearchParams({ username, password }).toString(),
        credentials: "same-origin",
      });
      if (res.ok) {
        location.reload();
        return;
      }
      if (res.status === 401) fail("用户名或密码错误");
      else if (res.status === 429) fail("尝试过于频繁，请 1 分钟后再试");
      else fail("登录失败，请稍后重试");
    } catch {
      fail("网络异常，请稍后重试");
    } finally {
      setPending(false);
    }
  });
}

async function getDownloadUrl(originalHref) {
  const downloadUrl = new URL(originalHref, location.href);
  if (!DATA.user) return downloadUrl.toString();
  const tokengenUrl = new URL(downloadUrl);
  tokengenUrl.searchParams.set("tokengen", "");
  const res = await fetch(tokengenUrl);
  if (!res.ok) throw new Error("获取下载令牌失败");
  downloadUrl.searchParams.set("token", await res.text());
  return downloadUrl.toString();
}

async function writeClipboard(value) {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(value);
      return;
    } catch { /* HTTP contexts may not grant Clipboard API access. */ }
  }
  const input = document.createElement("textarea");
  input.value = value;
  input.style.position = "fixed";
  input.style.opacity = "0";
  document.body.appendChild(input);
  input.select();
  const copied = document.execCommand("copy");
  input.remove();
  if (!copied) throw new Error("浏览器未允许写入剪贴板");
}

async function copyDownloadUrl(url) {
  try {
    const downloadUrl = await getDownloadUrl(url);
    try {
      await writeClipboard(downloadUrl);
      showToast(DATA.user ? "已复制下载链接（永久有效，请妥善保管）" : "已复制下载链接");
    } catch {
      prompt("浏览器未允许自动复制，请手动复制下载链接：", downloadUrl);
    }
  } catch (err) {
    showToast(`复制下载链接失败：${err.message}`);
  }
}

function copyDownloadLink(index) {
  const file = DATA.paths[index];
  if (!file) return;
  const isDir = file.path_type.endsWith("Dir");
  if (isDir && !DATA.allow_archive) return;
  copyDownloadUrl(newUrl(file.name) + (isDir ? "?zip" : ""));
}

let downloadWithTokenBound = false;

function setupDownloadWithToken() {
  if (downloadWithTokenBound) return;
  downloadWithTokenBound = true;
  document.addEventListener("click", async event => {
    const link = event.target.closest?.("a.dlwt");
    if (!link) return;
    event.preventDefault();
    try {
      const downloadUrl = await getDownloadUrl(link.getAttribute("href"));
      const tempA = document.createElement("a");
      tempA.href = downloadUrl;
      tempA.download = "";
      document.body.appendChild(tempA);
      tempA.click();
      tempA.remove();
    } catch (err) {
      showToast(`下载失败：${err.message}`);
    }
  });
}

function setupSearch() {
  const $searchbar = document.querySelector(".searchbar");
  const $input = document.getElementById("search");
  const $clear = document.querySelector(".search-clear");
  const syncClear = () => {
    const hasQuery = Boolean($input.value.trim());
    $clear.classList.toggle("hidden", !hasQuery);
    $searchbar.classList.toggle("has-query", hasQuery);
  };
  $searchbar.classList.remove("hidden");
  $searchbar.addEventListener("submit", event => {
    event.preventDefault();
    const q = String(new FormData($searchbar).get("q") || "").trim();
    navigateDirectory(DATA.href, { query: q });
  });
  $input.addEventListener("input", syncClear);
  $clear.addEventListener("click", () => {
    $input.value = "";
    syncClear();
    $searchbar.requestSubmit();
  });
  if (PARAMS.q) $input.value = PARAMS.q;
  syncClear();
}

function setupUploadFile() {
  document.querySelector(".upload-file").classList.remove("hidden");
  document.getElementById("file").addEventListener("change", async e => {
    const files = e.target.files;
    for (let file of files) {
      new Uploader(file, []).upload();
    }
  });
}

let itemDialogKind = "folder";
let moveDialogResolver = null;
let moveDialogOriginalPath = "";
let moveDialogSelectedPath = "/";
let directoryPickerPath = "/";
let directoryPickerRequest = 0;
let directoryPickerLoading = false;
let directoryPickerFailed = false;
let directoryPickerCanWrite = false;
let itemDialogPending = false;
let pathDialogHandler = null;

function setItemDialogPending(pending, label = "") {
  itemDialogPending = pending;
  const dialog = document.getElementById("item-dialog");
  const form = document.getElementById("item-dialog-form");
  const submit = document.getElementById("item-dialog-submit");
  form.setAttribute("aria-busy", String(pending));
  document.getElementById("item-dialog-input").disabled = pending;
  document.getElementById("item-dialog-cancel").disabled = pending;
  document.getElementById("item-dialog-x").disabled = pending;
  submit.disabled = pending;
  if (label) submit.textContent = label;
  dialog.querySelectorAll(".directory-enter").forEach(button => { button.disabled = pending; });
  if (!pending && itemDialogKind === "move") updateDirectoryPickerSelection();
}

async function submitPathDialog(newPath, idleLabel, pendingLabel) {
  if (newPath === moveDialogOriginalPath || !pathDialogHandler) {
    document.getElementById("item-dialog").close();
    return;
  }
  setItemDialogPending(true, pendingLabel);
  try {
    const result = await pathDialogHandler(newPath);
    const resolve = moveDialogResolver;
    moveDialogResolver = null;
    pathDialogHandler = null;
    document.getElementById("item-dialog").close();
    if (resolve) resolve(result);
  } catch (err) {
    setItemDialogPending(false, idleLabel);
    if (!err.cancelled) showItemDialogError(friendlyError(err));
  }
}

function setupItemDialog() {
  const $dialog = document.getElementById("item-dialog");
  const $form = document.getElementById("item-dialog-form");
  const $input = document.getElementById("item-dialog-input");
  const $error = document.getElementById("item-dialog-error");
  const $submit = document.getElementById("item-dialog-submit");
  const $cancel = document.getElementById("item-dialog-cancel");
  const $close = document.getElementById("item-dialog-x");

  const close = () => { if (!itemDialogPending) $dialog.close(); };
  $cancel.addEventListener("click", close);
  $close.addEventListener("click", close);
  $dialog.addEventListener("cancel", event => { if (itemDialogPending) event.preventDefault(); });
  document.getElementById("directory-parent").addEventListener("click", () => {
    if (directoryPickerPath !== "/" && !directoryPickerLoading && !itemDialogPending) {
      loadDirectoryPicker(parentDirectoryPath(directoryPickerPath));
    }
  });
  $dialog.addEventListener("close", () => {
    document.body.classList.remove("dialog-open");
    itemDialogPending = false;
    directoryPickerRequest++;
    pathDialogHandler = null;
    const resolve = moveDialogResolver;
    moveDialogResolver = null;
    if (resolve) resolve(null);
  });
  $dialog.addEventListener("click", event => {
    if (event.target !== $dialog || itemDialogPending) return;
    const rect = $dialog.getBoundingClientRect();
    const inside = event.clientX >= rect.left && event.clientX <= rect.right && event.clientY >= rect.top && event.clientY <= rect.bottom;
    if (!inside) close();
  });
  $input.addEventListener("input", () => {
    $error.textContent = "";
    $error.classList.remove("visible");
  });

  $form.addEventListener("submit", async event => {
    event.preventDefault();
    if (itemDialogPending) return;
    if (itemDialogKind === "move") {
      if (!directoryPickerCanWrite) {
        showItemDialogError("目标目录为只读，请选择具有写入权限的目录");
        return;
      }
      await submitPathDialog(moveDialogSelectedPath + baseName(moveDialogOriginalPath), "移动到此处", "正在移动…");
      return;
    }
    if (itemDialogKind === "rename") {
      const name = $input.value.trim();
      if (!name) return showItemDialogError("请输入新名称");
      if (name === "." || name === ".." || /[\/\\]/.test(name)) {
        return showItemDialogError("名称不能为 . 或 ..，也不能包含 / 和 \\");
      }
      const parentPath = moveDialogOriginalPath.slice(0, moveDialogOriginalPath.lastIndexOf("/") + 1);
      await submitPathDialog(parentPath + name, "重命名", "正在重命名…");
      return;
    }
    const name = $input.value.trim();
    if (!name) {
      showItemDialogError(itemDialogKind === "folder" ? "请输入文件夹名称" : "请输入文件名称");
      return;
    }
    if (name === "." || name === ".." || /[\/\\]/.test(name)) {
      showItemDialogError("名称不能为 . 或 ..，也不能包含 / 和 \\");
      return;
    }

    setItemDialogPending(true, "正在创建…");
    $error.classList.remove("visible");
    try {
      if (itemDialogKind === "folder") await createFolder(name);
      else await createFile(name);
    } catch (err) {
      const messages = {
        "already-exists": "当前目录已存在同名项目，请更换名称",
        "precondition-failed": "当前目录已存在同名项目，请更换名称",
        "upload-disabled": "上传功能已禁用，无法创建",
        "delete-disabled": "当前权限不足，无法创建",
      };
      showItemDialogError(messages[err.code] || friendlyError(err));
      setItemDialogPending(false, "创建");
    }
  });
}

function openItemDialog(kind) {
  closeMenus();
  itemDialogKind = kind;
  const isFolder = kind === "folder";
  const $dialog = document.getElementById("item-dialog");
  const $input = document.getElementById("item-dialog-input");
  document.getElementById("item-dialog-field").classList.remove("hidden");
  document.getElementById("directory-picker").classList.add("hidden");
  document.getElementById("item-dialog-icon").innerHTML = getPathSvg(isFolder ? "Dir" : "File");
  document.getElementById("item-dialog-title").textContent = isFolder ? "新建文件夹" : "新建文件";
  document.getElementById("item-dialog-description").textContent = isFolder ? "在当前目录中创建一个新的文件夹" : "在当前目录中创建一个空白文件";
  document.getElementById("item-dialog-label").textContent = isFolder ? "文件夹名称" : "文件名称";
  $input.placeholder = isFolder ? "例如：项目资料" : "例如：说明文档.md";
  $input.value = "";
  const $error = document.getElementById("item-dialog-error");
  $error.textContent = "";
  $error.classList.remove("visible");
  const $submit = document.getElementById("item-dialog-submit");
  $submit.disabled = false;
  $submit.textContent = "创建";
  document.getElementById("item-dialog-cancel").disabled = false;
  document.getElementById("item-dialog-x").disabled = false;
  document.body.classList.add("dialog-open");
  $dialog.showModal();
  requestAnimationFrame(() => $input.focus());
}

function preparePathDialog(filePath, kind) {
  closeMenus();
  itemDialogKind = kind;
  moveDialogOriginalPath = filePath;
  const isRename = kind === "rename";
  const dialog = document.getElementById("item-dialog");
  document.getElementById("item-dialog-icon").innerHTML = `<span class="file-icon">${isRename ? ICONS.rename : ICONS.move}</span>`;
  document.getElementById("item-dialog-title").textContent = isRename ? "重命名" : "移动";
  document.getElementById("item-dialog-description").textContent = isRename ? "输入新的项目名称，所在目录保持不变" : "浏览并选择目标文件夹，项目名称保持不变";
  const error = document.getElementById("item-dialog-error");
  error.textContent = "";
  error.classList.remove("visible");
  document.getElementById("item-dialog-cancel").disabled = false;
  document.getElementById("item-dialog-x").disabled = false;
  document.body.classList.add("dialog-open");
  return dialog;
}

function openRenameDialog(filePath, handler) {
  const dialog = preparePathDialog(filePath, "rename");
  const input = document.getElementById("item-dialog-input");
  document.getElementById("item-dialog-field").classList.remove("hidden");
  document.getElementById("directory-picker").classList.add("hidden");
  document.getElementById("item-dialog-label").textContent = "新名称";
  const submit = document.getElementById("item-dialog-submit");
  submit.disabled = false;
  submit.textContent = "重命名";
  input.disabled = false;
  input.placeholder = "请输入新名称";
  input.value = baseName(filePath);
  return new Promise(resolve => {
    moveDialogResolver = resolve;
    pathDialogHandler = handler;
    dialog.showModal();
    requestAnimationFrame(() => {
      input.focus();
      input.select();
    });
  });
}

function openMoveDialog(filePath, handler) {
  const dialog = preparePathDialog(filePath, "move");
  document.getElementById("item-dialog-field").classList.add("hidden");
  document.getElementById("directory-picker").classList.remove("hidden");
  const submit = document.getElementById("item-dialog-submit");
  submit.disabled = true;
  submit.textContent = "移动到此处";
  const parentPath = filePath.slice(0, filePath.lastIndexOf("/") + 1) || "/";
  return new Promise(resolve => {
    moveDialogResolver = resolve;
    pathDialogHandler = handler;
    dialog.showModal();
    loadDirectoryPicker(parentPath);
  });
}

function normalizeDirectoryPath(path) {
  let normalized = path && path.startsWith("/") ? path : `/${path || ""}`;
  if (!normalized.endsWith("/")) normalized += "/";
  return normalized;
}

function parentDirectoryPath(path) {
  const parts = normalizeDirectoryPath(path).split("/").filter(Boolean);
  parts.pop();
  return parts.length ? `/${parts.join("/")}/` : "/";
}

function directoryApiUrl(path) {
  const prefix = DATA.uri_prefix.slice(0, -1);
  const encodedPath = normalizeDirectoryPath(path).split("/").map(encodeURIComponent).join("/");
  return `${location.origin}${prefix}${encodedPath}?json`;
}

const DIRECTORY_TREE_ICONS = {
  chevron: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 18 6-6-6-6"/></svg>`,
  folder: ICONS.folder,
  home: `<svg viewBox="0 0 24 24" aria-hidden="true"><g fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m3 11 9-8 9 8"/><path d="M5 10v10h14V10M9 20v-6h6v6"/></g></svg>`,
};
let lastDirectoryLinkClick = { path: "", time: 0 };
const directoryTreeNodes = new Map();
const directoryTreeMedia = window.matchMedia("(max-width: 900px)");
let directoryTreeLastFocus = null;

function directoryTreeNode(path, name) {
  const normalizedPath = normalizeDirectoryPath(path);
  if (!directoryTreeNodes.has(normalizedPath)) {
    directoryTreeNodes.set(normalizedPath, {
      path: normalizedPath,
      name: name || (normalizedPath === "/" ? "全部文件" : normalizedPath.split("/").filter(Boolean).pop()),
      children: [],
      loaded: false,
      loading: false,
      expanded: normalizedPath === "/",
      error: "",
      knownEmpty: false,
    });
  }
  return directoryTreeNodes.get(normalizedPath);
}

function directoryHref(path) {
  const url = new URL(directoryApiUrl(path));
  return url.pathname;
}

let directoryNavigationRequest = 0;
let directoryNavigationPending = "";

function updateDirectoryControls() {
  const download = document.querySelector(".download");
  download.href = `${baseUrl()}?zip`;
  download.title = "下载文件夹（ZIP 压缩包）";
  download.classList.add("dlwt");
  download.classList.toggle("hidden", !DATA.allow_archive);
  for (const selector of [".new-folder", ".new-file", ".upload-file"]) {
    document.querySelector(selector).classList.toggle("hidden", !DATA.allow_upload);
  }
  document.querySelector(".searchbar").classList.toggle("hidden", !DATA.allow_search);
}

function updateDirectoryDrawerPath() {
  const parts = normalizeDirectoryPath(DATA.href).split("/").filter(Boolean);
  const label = parts.length ? `全部文件 / ${parts.join(" / ")}` : "全部文件";
  const current = document.getElementById("directory-drawer-current");
  current.textContent = label;
  current.title = label;
}

function updateDirectoryEmptyNote() {
  DIR_EMPTY_NOTE = PARAMS.q
    ? "未找到匹配结果"
    : DATA.dir_exists
      ? "空文件夹"
      : DATA.allow_upload
        ? "上传文件后将自动创建此文件夹"
        : "目录不存在或已被删除";
}

function directoryPathFromPathname(pathname) {
  const prefix = DATA.uri_prefix.slice(0, -1);
  let path = prefix && pathname.startsWith(prefix) ? pathname.slice(prefix.length) : pathname;
  try {
    path = path.split("/").map(decodeURIComponent).join("/");
  } catch (_) { /* Keep the encoded path if it contains malformed escape sequences. */ }
  return normalizeDirectoryPath(path);
}

function isPlainDirectoryClick(event, link) {
  return !event.defaultPrevented && event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey
    && link && !link.target && !link.hasAttribute("download");
}

async function expandDirectoryTreeCurrentPath() {
  const currentPath = normalizeDirectoryPath(DATA.href);
  const parts = currentPath.split("/").filter(Boolean);
  const ancestors = ["/"];
  for (let index = 0; index < parts.length - 1; index++) {
    ancestors.push(`/${parts.slice(0, index + 1).join("/")}/`);
  }
  for (const path of ancestors) {
    const node = directoryTreeNode(path);
    node.expanded = true;
    if (!node.loaded) await loadDirectoryTreeNode(path);
  }
  updateDirectoryDrawerPath();
  renderDirectoryTree();
}

async function navigateDirectory(path, options = {}) {
  const normalizedPath = normalizeDirectoryPath(path);
  const query = String(options.query || "").trim();
  const sort = options.sort || PARAMS.sort || "mtime";
  const order = options.order === "asc" ? "asc" : options.order === "desc" ? "desc" : (PARAMS.order || "desc");
  const pushHistory = options.pushHistory !== false;
  if (normalizedPath === normalizeDirectoryPath(DATA.href) && query === (PARAMS.q || "") && sort === PARAMS.sort && order === PARAMS.order) {
    if (directoryTreeMedia.matches) closeDirectoryDrawer();
    return true;
  }

  const previousParams = new URLSearchParams(PARAMS);
  const targetParams = new URLSearchParams();
  if (query) targetParams.set("q", query);
  targetParams.set("sort", sort);
  targetParams.set("order", order);
  const apiUrl = new URL(directoryApiUrl(normalizedPath));
  for (const [key, value] of targetParams) apiUrl.searchParams.set(key, value);
  const requestId = ++directoryNavigationRequest;
  const browser = document.querySelector(".browser");
  directoryNavigationPending = normalizedPath;
  browser.classList.add("is-loading");
  browser.setAttribute("aria-busy", "true");
  renderDirectoryTree();

  try {
    const res = await request(apiUrl, { timeout: 20000 });
    const nextData = await res.json();
    if (requestId !== directoryNavigationRequest) return false;
    const paths = Array.isArray(nextData) ? nextData : (nextData.paths || []);
    for (const key of Object.keys(PARAMS)) delete PARAMS[key];
    Object.assign(PARAMS, { sort, order });
    if (query) PARAMS.q = query;
    DATA = {
      ...DATA,
      ...nextData,
      href: normalizedPath,
      uri_prefix: DATA.uri_prefix,
      kind: "Index",
      paths,
    };
    updateDirectoryEmptyNote();

    const targetUrl = `${directoryHref(normalizedPath)}?${targetParams.toString()}`;
    if (pushHistory) history.pushState({ dufsDirectory: true }, "", targetUrl);
    else history.replaceState({ dufsDirectory: true }, "", targetUrl);

    {
      const siteName = (DATA.site_name || "").trim() || "Dufs";
      document.title = DATA.href === "/" ? siteName : `${siteName} - ${DATA.href}`;
    }
    addBreadcrumb(DATA.href, DATA.uri_prefix);
    updateAccessBadge();
    updateDirectoryControls();
    currentFilter = "all";
    renderPathsTableHead();
    renderPathsTableBody();
    setupDirectorySummary();
    applyCategoryFilter("all");
    const searchInput = document.getElementById("search");
    searchInput.value = query;
    searchInput.dispatchEvent(new Event("input", { bubbles: true }));
    updateDirectoryDrawerPath();
    renderDirectoryTree();
    expandDirectoryTreeCurrentPath().catch(() => {});
    if (directoryTreeMedia.matches) closeDirectoryDrawer(false);
    if (options.scroll !== false) window.scrollTo({ top: 0, behavior: "auto" });
    return true;
  } catch (err) {
    if (requestId !== directoryNavigationRequest) return false;
    if (!pushHistory) {
      history.replaceState({ dufsDirectory: true }, "", `${directoryHref(DATA.href)}?${previousParams.toString()}`);
    }
    showToast(`目录加载失败：${friendlyError(err)}`);
    return false;
  } finally {
    if (requestId === directoryNavigationRequest) {
      directoryNavigationPending = "";
      browser.classList.remove("is-loading");
      browser.setAttribute("aria-busy", "false");
      renderDirectoryTree();
    }
  }
}

function renderDirectoryTree() {
  const container = document.getElementById("directory-tree");
  if (!container) return;
  const activeElement = document.activeElement;
  const focusToken = container.contains(activeElement) ? activeElement.dataset.directoryFocus : "";
  const fragment = document.createDocumentFragment();
  fragment.append(renderDirectoryNode("/", 0));
  container.replaceChildren(fragment);
  if (focusToken) {
    const target = [...container.querySelectorAll("[data-directory-focus]")]
      .find(element => element.dataset.directoryFocus === focusToken);
    target?.focus({ preventScroll: true });
  }
}

function renderDirectoryNode(path, level) {
  const node = directoryTreeNode(path);
  const wrapper = document.createElement("div");
  wrapper.className = "directory-node";
  const row = document.createElement("div");
  row.className = "directory-node-row";
  row.style.setProperty("--level", level);

  const toggle = document.createElement("button");
  toggle.type = "button";
  toggle.className = "directory-node-toggle";
  toggle.dataset.directoryFocus = `toggle:${node.path}`;
  toggle.innerHTML = DIRECTORY_TREE_ICONS.chevron;
  const isRoot = node.path === "/";
  if (isRoot) node.expanded = true;
  const isLeaf = isRoot || node.knownEmpty || (node.loaded && node.children.length === 0);
  toggle.classList.toggle("leaf", isLeaf);
  toggle.tabIndex = isLeaf ? -1 : 0;
  toggle.setAttribute("aria-label", `${node.expanded ? "收起" : "展开"} ${node.name}`);
  toggle.setAttribute("aria-expanded", String(node.expanded));
  toggle.disabled = node.loading;
  toggle.addEventListener("click", async () => {
    node.expanded = !node.expanded;
    if (node.expanded && !node.loaded && !node.loading) {
      await loadDirectoryTreeNode(node.path);
    } else {
      renderDirectoryTree();
    }
  });

  const link = document.createElement("a");
  link.className = "directory-node-link";
  link.classList.toggle("root", node.path === "/");
  link.classList.toggle("pending", directoryNavigationPending === node.path);
  link.href = directoryHref(node.path);
  link.title = node.name;
  link.dataset.directoryFocus = `link:${node.path}`;
  link.innerHTML = node.path === "/" ? DIRECTORY_TREE_ICONS.home : DIRECTORY_TREE_ICONS.folder;
  const label = document.createElement("span");
  label.className = "directory-node-label";
  label.textContent = node.name;
  link.append(label);
  if (normalizeDirectoryPath(DATA.href) === node.path) {
    link.classList.add("current");
    link.setAttribute("aria-current", "page");
  }
  link.addEventListener("click", event => {
    if (!isPlainDirectoryClick(event, link)) return;
    event.preventDefault();
    const now = Date.now();
    const isDoubleClick = lastDirectoryLinkClick.path === node.path && now - lastDirectoryLinkClick.time < 350;
    lastDirectoryLinkClick = { path: node.path, time: now };
    if (directoryTreeMedia.matches) closeDirectoryDrawer();
    navigateDirectory(node.path);
    if (isDoubleClick && !node.expanded) {
      node.expanded = true;
      if (!node.loaded && !node.loading) void loadDirectoryTreeNode(node.path);
      else renderDirectoryTree();
    }
  });
  row.append(toggle, link);
  wrapper.append(row);

  if (node.expanded) {
    const children = document.createElement("div");
    children.className = "directory-node-children";
    if (node.loading) {
      const loading = document.createElement("p");
      loading.className = "directory-tree-message";
      loading.textContent = "正在读取子目录…";
      children.append(loading);
    }
    if (node.error) {
      const error = document.createElement("p");
      error.className = "directory-tree-error";
      error.style.setProperty("--level", level);
      error.textContent = `读取失败：${node.error}`;
      const retry = document.createElement("button");
      retry.type = "button";
      retry.className = "directory-tree-retry";
      retry.dataset.directoryFocus = `retry:${node.path}`;
      retry.textContent = "重试";
      retry.addEventListener("click", () => loadDirectoryTreeNode(node.path));
      error.append(retry);
      children.append(error);
    }
    if (node.loaded) {
      for (const childPath of node.children) children.append(renderDirectoryNode(childPath, level + 1));
    }
    wrapper.append(children);
  }
  return wrapper;
}

async function loadDirectoryTreeNode(path) {
  const node = directoryTreeNode(path);
  if (node.loading) return;
  node.loading = true;
  node.error = "";
  renderDirectoryTree();
  try {
    const res = await request(directoryApiUrl(node.path), { timeout: 15000 });
    const data = await res.json();
    const paths = Array.isArray(data) ? data : (data.paths || []);
    const directories = paths
      .filter(file => file && file.path_type.endsWith("Dir"))
      .sort((a, b) => a.name.localeCompare(b.name, "zh-CN"));
    node.children = directories.map(directory => {
      const childPath = `${node.path}${directory.name}/`;
      const child = directoryTreeNode(childPath, directory.name);
      child.knownEmpty = Number(directory.size) === 0;
      return childPath;
    });
    node.loaded = true;
  } catch (err) {
    node.loaded = false;
    node.error = friendlyError(err);
  } finally {
    node.loading = false;
    renderDirectoryTree();
  }
}

function syncDirectoryTreeLayout() {
  const isMobile = directoryTreeMedia.matches;
  const sidebar = document.getElementById("directory-sidebar");
  if (isMobile) {
    sidebar.setAttribute("role", "dialog");
    sidebar.setAttribute("aria-modal", "true");
  } else {
    closeDirectoryDrawer(false);
    sidebar.removeAttribute("role");
    sidebar.removeAttribute("aria-modal");
  }
}

function openDirectoryDrawer() {
  if (!directoryTreeMedia.matches) return;
  directoryTreeLastFocus = document.activeElement;
  document.body.classList.add("directory-drawer-open");
  document.getElementById("directory-tree-open").setAttribute("aria-expanded", "true");
  setTimeout(() => {
    if (document.body.classList.contains("directory-drawer-open")) {
      document.getElementById("directory-drawer-close").focus({ preventScroll: true });
    }
  }, 230);
}

function closeDirectoryDrawer(restoreFocus = true) {
  const wasOpen = document.body.classList.contains("directory-drawer-open");
  document.body.classList.remove("directory-drawer-open");
  document.getElementById("directory-tree-open").setAttribute("aria-expanded", "false");
  if (wasOpen && restoreFocus && directoryTreeLastFocus?.isConnected) {
    directoryTreeLastFocus.focus({ preventScroll: true });
  }
}

function trapDirectoryDrawerFocus(event) {
  if (!directoryTreeMedia.matches || !document.body.classList.contains("directory-drawer-open")) return;
  if (event.key === "Escape") {
    event.preventDefault();
    closeDirectoryDrawer();
    return;
  }
  if (event.key !== "Tab") return;
  const sidebar = document.getElementById("directory-sidebar");
  const focusable = [...sidebar.querySelectorAll("button:not(:disabled), a[href]")]
    .filter(element => element.getClientRects().length > 0 && getComputedStyle(element).visibility !== "hidden");
  if (!focusable.length) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

function setupDirectoryTree() {
  updateDirectoryDrawerPath();
  history.replaceState({ dufsDirectory: true }, "", location.href);
  syncDirectoryTreeLayout();
  renderDirectoryTree();
  document.getElementById("directory-tree-open").addEventListener("click", openDirectoryDrawer);
  document.getElementById("directory-drawer-close").addEventListener("click", () => closeDirectoryDrawer());
  document.getElementById("directory-backdrop").addEventListener("click", () => closeDirectoryDrawer());
  document.querySelector(".breadcrumb").addEventListener("click", event => {
    const link = event.target.closest("a[href]");
    if (!isPlainDirectoryClick(event, link)) return;
    const url = new URL(link.href, location.href);
    if (url.origin !== location.origin) return;
    event.preventDefault();
    navigateDirectory(directoryPathFromPathname(url.pathname));
  });
  window.addEventListener("popstate", () => {
    const params = new URLSearchParams(location.search);
    navigateDirectory(directoryPathFromPathname(location.pathname), {
      pushHistory: false,
      query: params.get("q") || "",
      sort: params.get("sort") || "mtime",
      order: params.get("order") || "desc",
      scroll: false,
    });
  });
  directoryTreeMedia.addEventListener("change", syncDirectoryTreeLayout);
  document.addEventListener("keydown", trapDirectoryDrawerFocus);
  expandDirectoryTreeCurrentPath().catch(() => {
    // Individual directory failures are rendered inline with a retry action.
  });
}

function updateDirectoryPickerSelection() {
  const sourceParent = moveDialogOriginalPath.slice(0, moveDialogOriginalPath.lastIndexOf("/") + 1) || "/";
  const current = document.getElementById("directory-current");
  current.textContent = directoryPickerPath;
  current.title = directoryPickerPath;
  const selection = document.getElementById("directory-selection");
  selection.textContent = directoryPickerCanWrite
    ? `已选择：${moveDialogSelectedPath}`
    : `当前目录为只读：${moveDialogSelectedPath}`;
  selection.title = selection.textContent;
  document.getElementById("directory-parent").disabled = directoryPickerPath === "/" || directoryPickerLoading || itemDialogPending;
  document.getElementById("item-dialog-submit").disabled = itemDialogPending || directoryPickerLoading || directoryPickerFailed || !directoryPickerCanWrite || moveDialogSelectedPath === sourceParent;
}

function renderDirectoryPickerList(directories) {
  const list = document.getElementById("directory-list");
  list.replaceChildren();
  const sourceDirectory = normalizeDirectoryPath(moveDialogOriginalPath);
  const visibleDirectories = directories.filter(directory => `${directoryPickerPath}${directory.name}/` !== sourceDirectory);
  if (!visibleDirectories.length) {
    const empty = document.createElement("p");
    empty.className = "directory-empty";
    empty.textContent = "此目录没有可进入的子文件夹，可以选择当前目录";
    list.append(empty);
    return;
  }
  for (const directory of visibleDirectories) {
    const path = `${directoryPickerPath}${directory.name}/`;
    const row = document.createElement("div");
    row.className = "directory-item";
    row.classList.toggle("selected", path === moveDialogSelectedPath);

    const option = document.createElement("button");
    option.type = "button";
    option.className = "directory-option";
    option.disabled = directory.allow_upload !== true;
    option.setAttribute("aria-pressed", String(path === moveDialogSelectedPath));
    option.insertAdjacentHTML("beforeend", ICONS.dir);
    const name = document.createElement("span");
    name.textContent = directory.name;
    option.append(name);
    if (option.disabled) {
      const reason = document.createElement("small");
      reason.textContent = "只读，不可移动至此";
      option.append(reason);
      option.title = reason.textContent;
    }
    option.addEventListener("click", () => {
      if (option.disabled) return;
      moveDialogSelectedPath = path;
      directoryPickerCanWrite = true;
      list.querySelectorAll(".directory-item").forEach(item => item.classList.remove("selected"));
      list.querySelectorAll(".directory-option").forEach(button => button.setAttribute("aria-pressed", "false"));
      row.classList.add("selected");
      option.setAttribute("aria-pressed", "true");
      updateDirectoryPickerSelection();
    });

    const enter = document.createElement("button");
    enter.type = "button";
    enter.className = "directory-enter";
    enter.textContent = "›";
    enter.title = `进入 ${directory.name}`;
    enter.setAttribute("aria-label", `进入 ${directory.name}`);
    enter.addEventListener("click", () => loadDirectoryPicker(path));
    row.append(option, enter);
    list.append(row);
  }
}

async function loadDirectoryPicker(path) {
  const normalizedPath = normalizeDirectoryPath(path);
  const requestId = ++directoryPickerRequest;
  directoryPickerPath = normalizedPath;
  moveDialogSelectedPath = normalizedPath;
  directoryPickerCanWrite = false;
  directoryPickerLoading = true;
  directoryPickerFailed = false;
  updateDirectoryPickerSelection();
  const list = document.getElementById("directory-list");
  const loading = document.createElement("p");
  loading.className = "directory-empty";
  loading.textContent = "正在读取文件夹…";
  list.replaceChildren(loading);
  try {
    const res = await request(directoryApiUrl(normalizedPath));
    const data = await res.json();
    if (requestId !== directoryPickerRequest || itemDialogKind !== "move") return;
    const paths = Array.isArray(data) ? data : (data.paths || []);
    const directories = paths.filter(file => file && file.path_type.endsWith("Dir")).sort((a, b) => a.name.localeCompare(b.name, "zh-CN"));
    directoryPickerCanWrite = !Array.isArray(data) && data.allow_upload === true;
    directoryPickerLoading = false;
    updateDirectoryPickerSelection();
    renderDirectoryPickerList(directories);
  } catch (err) {
    if (requestId !== directoryPickerRequest || itemDialogKind !== "move") return;
    directoryPickerLoading = false;
    directoryPickerFailed = true;
    updateDirectoryPickerSelection();
    const failure = document.createElement("p");
    failure.className = "directory-empty";
    failure.textContent = `读取目录失败：${friendlyError(err)}`;
    const retry = document.createElement("button");
    retry.type = "button";
    retry.className = "inline-retry";
    retry.textContent = "重试";
    retry.addEventListener("click", () => loadDirectoryPicker(normalizedPath));
    list.replaceChildren(failure, retry);
  }
}

function showItemDialogError(message) {
  const $error = document.getElementById("item-dialog-error");
  $error.textContent = message;
  $error.classList.add("visible");
  $error.tabIndex = -1;
  if (itemDialogKind === "move") {
    $error.focus();
    return;
  }
  const $input = document.getElementById("item-dialog-input");
  $input.focus();
  $input.select();
}

function setupNewFolder() {
  const $newFolder = document.querySelector(".new-folder");
  $newFolder.classList.remove("hidden");
  $newFolder.addEventListener("click", () => openItemDialog("folder"));
}

function setupNewFile() {
  const $newFile = document.querySelector(".new-file");
  $newFile.classList.remove("hidden");
  $newFile.addEventListener("click", () => openItemDialog("file"));
}

function setEditorStatus(message, isError = false) {
  const status = document.getElementById("editor-status");
  status.textContent = message;
  status.classList.toggle("hidden", !message);
  status.classList.toggle("error", isError);
}

function setupEditorDirtyTracking() {
  $editor.addEventListener("input", () => {
    editorDirty = true;
    setEditorStatus("有未保存的修改");
  });
  document.addEventListener("click", event => {
    if (!editorDirty) return;
    const link = event.target.closest?.("a[href]");
    if (!link?.closest(".breadcrumb, .head") || link.classList.contains("dlwt")) return;
    if (!window.confirm("当前文件有未保存的修改。确定放弃修改并离开吗？")) {
      event.preventDefault();
      event.stopImmediatePropagation();
    } else {
      editorDirty = false;
    }
  }, true);
}

async function loadEditorContent() {
  const loading = document.getElementById("editor-loading");
  loading.textContent = "正在读取文件…";
  loading.classList.remove("hidden");
  $editor.classList.add("hidden");
  setEditorStatus("");
  try {
    const res = await request(baseUrl(), { timeout: 30000 });
    const encoding = getEncoding(res.headers.get("content-type"));
    if (encoding === "utf-8") {
      $editor.value = await res.text();
    } else {
      const bytes = await res.arrayBuffer();
      $editor.value = new TextDecoder(encoding).decode(new DataView(bytes));
    }
    editorDirty = false;
    $editor.classList.remove("hidden");
    if (DATA.kind === "Edit" && DATA.allow_upload) document.querySelector(".save-btn").disabled = false;
  } catch (err) {
    setEditorStatus(`读取文件失败：${friendlyError(err)}`, true);
    const retry = document.createElement("button");
    retry.type = "button";
    retry.className = "inline-retry";
    retry.textContent = "重试";
    retry.addEventListener("click", loadEditorContent);
    document.getElementById("editor-status").append(" ", retry);
  } finally {
    loading.classList.add("hidden");
  }
}

async function setupEditorPage() {
  const url = baseUrl();
  document.getElementById("page-heading").textContent = baseName(url);
  if (DATA.auth) await setupAuth();

  const $download = document.querySelector(".download");
  $download.classList.remove("hidden");
  $download.classList.add("dlwt");
  $download.href = url;
  $download.querySelector(".action-label").textContent = "下载文件";
  const $copyLink = document.querySelector(".copy-download-link");
  $copyLink.classList.remove("hidden");
  $copyLink.addEventListener("click", () => copyDownloadUrl(url));
  if (DATA.user) setupDownloadWithToken();

  if (DATA.kind == "Edit") {
    if (DATA.allow_upload && DATA.allow_delete) {
      for (const operation of ["move", "rename"]) {
        const $button = document.querySelector(`.${operation}-file`);
        $button.classList.remove("hidden");
        $button.addEventListener("click", async () => {
          if (editorDirty && !window.confirm("当前文件有未保存的修改。确定放弃修改并继续吗？")) return;
          const query = location.href.slice(url.length);
          const newFileUrl = await doMovePath(url, operation);
          if (newFileUrl) {
            editorDirty = false;
            location.href = newFileUrl + query;
          }
        });
      }
    }

    if (DATA.allow_delete) {
      const $deleteFile = document.querySelector(".delete-file");
      $deleteFile.classList.remove("hidden");
      $deleteFile.addEventListener("click", async () => {
        if (editorDirty && !window.confirm("当前文件有未保存的修改。确定放弃修改并删除文件吗？")) return;
        const name = baseName(url);
        await doDeletePath(name, url, () => {
          editorDirty = false;
          location.href = location.href.split("/").slice(0, -1).join("/");
        });
      });
    }

    if (DATA.editable && DATA.allow_upload) {
      const $saveBtn = document.querySelector(".save-btn");
      $saveBtn.classList.remove("hidden");
      $saveBtn.disabled = true;
      $saveBtn.addEventListener("click", saveChange);
      setupEditorDirtyTracking();
    }
  }

  if (!DATA.editable) {
    const $notEditable = document.querySelector(".not-editable");
    const ext = extName(baseName(url)).toLowerCase();
    if (IFRAME_FORMATS.includes(ext)) {
      $notEditable.insertAdjacentHTML("afterend", `<iframe src="${url}" sandbox width="100%" height="${window.innerHeight - 100}px" title="文件预览"></iframe>`);
    } else {
      const fileName = baseName(url);
      const fileIcon = document.createElement("span");
      fileIcon.className = "preview-file-icon";
      fileIcon.setAttribute("aria-hidden", "true");
      fileIcon.innerHTML = getPathSvg({ name: fileName, path_type: "File" });
      const title = document.createElement("h2");
      title.className = "preview-title";
      title.textContent = "暂不支持在线预览";
      const description = document.createElement("p");
      description.className = "preview-description";
      description.textContent = `“${fileName}” 可在下载后使用合适的应用打开。`;
      const download = document.createElement("a");
      download.className = "preview-download";
      download.href = url;
      download.download = fileName;
      download.setAttribute("aria-label", `下载文件 ${fileName}`);
      download.innerHTML = ICONS.download;
      download.append(document.createTextNode("下载文件"));
      $notEditable.replaceChildren(fileIcon, title, description, download);
      $notEditable.classList.remove("hidden");
    }
    return;
  }

  $editor.readOnly = DATA.kind == "View" || !DATA.allow_upload;
  await loadEditorContent();
}

/**
 * Delete path
 * @param {number} index
 * @returns
 */
async function deletePath(index) {
  const file = DATA.paths[index];
  if (!file) return;
  await doDeletePath(file.name, newUrl(file.name), () => {
    document.getElementById(`addPath${index}`)?.remove();
    document.getElementById(`addPathCard${index}`)?.remove();
    DATA.paths[index] = null;
    const paths = DATA.paths.filter(Boolean);
    updatePageMeta(DATA.href === "/" ? "全部文件" : DATA.href.split("/").filter(Boolean).pop(), paths.length);
    updateFilterCounts();
    applyCategoryFilter(currentFilter);
  });
}

async function doDeletePath(name, url, cb) {
  const file = (DATA.paths || []).find(item => item && item.name === name);
  const isDir = file?.path_type.endsWith("Dir") || false;
  let path = url;
  try { path = decodeURIComponent(new URL(url, location.href).pathname); } catch {}
  const confirmed = await confirmAction({
    title: "删除这个项目？",
    description: isDir ? "文件夹中的所有内容也将被永久删除，且无法撤销。" : "此操作将永久删除该文件，且无法撤销。",
    name,
    path,
    keepOpen: true,
  });
  if (!confirmed) return false;
  const attemptDelete = async () => {
    setDeleteDialogPending(true);
    try {
      await checkAuth();
      await request(url, { method: "DELETE" });
      setDeleteDialogPending(false);
      document.getElementById("delete-dialog").close();
      await cb();
      showToast(`已删除「${name}」`);
      return true;
    } catch (err) {
      setDeleteDialogPending(false);
      const messages = {
        "readonly-descendant": "目录包含只读内容，无法删除",
        "delete-disabled": "删除功能已禁用，无法删除",
      };
      const error = document.getElementById("delete-error");
      error.textContent = messages[err.code] || friendlyError(err);
      error.classList.add("visible");
      document.getElementById("delete-confirm").focus();
      return false;
    }
  };
  // The first confirmation resolves once; later clicks invoke a fresh attempt.
  confirmationRetry = attemptDelete;
  return attemptDelete();
}

/**
 * Move or rename path
 * @param {number} index
 * @param {"move" | "rename"} operation
 */
async function changePath(index, operation) {
  const file = DATA.paths[index];
  if (!file) return;
  const fileUrl = newUrl(file.name);
  const newFileUrl = await doMovePath(fileUrl, operation);
  if (newFileUrl) {
    location.href = newFileUrl.split("/").slice(0, -1).join("/");
  }
}

async function movePath(index) {
  await changePath(index, "move");
}

async function renamePath(index) {
  await changePath(index, "rename");
}

async function doMovePath(fileUrl, operation = "move") {
  const fileUrlObj = new URL(fileUrl);
  const prefix = DATA.uri_prefix.slice(0, -1);
  const filePath = decodeURIComponent(fileUrlObj.pathname.slice(prefix.length));
  const actionLabel = operation === "rename" ? "重命名" : "移动";
  const execute = async newPath => {
    if (!newPath || filePath === newPath) return null;
    const newFileUrl = fileUrlObj.origin + prefix + newPath.split("/").map(encodeURIComponent).join("/");
    await checkAuth();
    const existing = await request(newFileUrl, { method: "HEAD", allowStatuses: [404] });
    if (existing.status === 200) {
      const confirmed = await confirmAction({
        title: "目标已存在",
        description: `目标路径已有同名项目，继续${actionLabel}将覆盖它。`,
        name: baseName(newPath),
        path: newPath,
        confirmLabel: "覆盖",
      });
      if (!confirmed) {
        const err = new Error("已取消操作");
        err.cancelled = true;
        throw err;
      }
    }
    await request(fileUrl, {
      method: "MOVE",
      headers: { "Destination": newFileUrl },
    });
    showToast(`已${actionLabel}「${baseName(filePath)}」`);
    return newFileUrl;
  };
  return operation === "rename"
    ? openRenameDialog(filePath, execute)
    : openMoveDialog(filePath, execute);
}


/**
 * Save editor change
 */
async function saveChange() {
  const button = document.querySelector(".save-btn");
  const label = button.querySelector(".action-label");
  button.disabled = true;
  button.setAttribute("aria-busy", "true");
  label.textContent = "正在保存…";
  setEditorStatus("");
  try {
    await checkAuth();
    await request(baseUrl(), {
      method: "PUT",
      body: $editor.value,
    });
    editorDirty = false;
    rememberToast("文件已保存");
    location.reload();
  } catch (err) {
    setEditorStatus(`保存失败：${friendlyError(err)}。修改仍保留在编辑器中，请重试。`, true);
  } finally {
    button.disabled = false;
    button.removeAttribute("aria-busy");
    label.textContent = "保存";
  }
}

async function checkAuth(variant) {
  if (!DATA.auth) return;
  const qs = variant ? `?${variant}` : "";
  const res = await request(baseUrl() + qs, {
    method: "CHECKAUTH",
    headers: { "X-Requested-With": "XMLHttpRequest" },
    timeout: 10000,
  });
  showAuthenticatedUser(await res.text());
}

async function logout() {
  if (!DATA.auth) return;
  const url = baseUrl();
  try {
    await fetch(`${DATA.uri_prefix}__dufs_login__?logout`, {
      method: "POST",
      credentials: "same-origin",
    });
  } finally {
    location.href = url;
  }
}

/**
 * Create a folder
 * @param {string} name
 */
async function createFolder(name) {
  const url = newUrl(name);
  await checkAuth();
  await request(url, { method: "MKCOL" });
  location.href = url;
}

async function createFile(name) {
  if ((DATA.paths || []).some(file => file && file.name === name)) {
    const err = new Error("当前目录已存在同名项目，请更换名称");
    err.code = "already-exists";
    throw err;
  }
  const url = newUrl(name);
  await checkAuth();
  await request(url, {
    method: "PUT",
    headers: { "If-None-Match": "*" },
    body: "",
  });
  rememberToast(`已创建文件「${name}」`);
  const params = new URLSearchParams(PARAMS);
  location.href = `${baseUrl()}?${params.toString()}`;
}

async function addFileEntries(entries, dirs) {
  for (const entry of entries) {
    if (entry.isFile) {
      entry.file(file => {
        new Uploader(file, dirs).upload();
      });
    } else if (entry.isDirectory) {
      const dirReader = entry.createReader();

      const successCallback = entries => {
        if (entries.length > 0) {
          addFileEntries(entries, [...dirs, entry.name]);
          dirReader.readEntries(successCallback);
        }
      };

      dirReader.readEntries(successCallback);
    }
  }
}


function newUrl(name) {
  let url = baseUrl();
  if (!url.endsWith("/")) url += "/";
  url += name.split("/").map(encodeURIComponent).join("/");
  return url;
}

function baseUrl() {
  return location.href.split(/[?#]/)[0];
}

function baseName(url) {
  return decodeURIComponent(url.split("/").filter(v => v.length > 0).slice(-1)[0]);
}

function extName(filename) {
  const dotIndex = filename.lastIndexOf('.');

  if (dotIndex === -1 || dotIndex === 0 || dotIndex === filename.length - 1) {
    return '';
  }

  return filename.substring(dotIndex);
}

const FILE_TYPE_EXTS = {
  image: [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".svg", ".webp", ".ico", ".tif", ".tiff", ".avif"],
  video: [".mp4", ".mov", ".avi", ".wmv", ".flv", ".webm", ".mkv", ".m4v", ".mpg", ".mpeg"],
  audio: [".mp3", ".ogg", ".wav", ".m4a", ".flac", ".aac", ".wma", ".opus"],
  archive: [".zip", ".tar", ".gz", ".bz2", ".xz", ".7z", ".rar", ".tgz", ".zst"],
  code: [".js", ".mjs", ".ts", ".jsx", ".tsx", ".html", ".htm", ".css", ".scss", ".rs", ".py", ".go", ".java", ".c", ".h", ".cpp", ".hpp", ".cs", ".php", ".rb", ".swift", ".kt", ".sh", ".bash", ".ps1", ".bat", ".cmd", ".sql", ".vue", ".svelte", ".json", ".yaml", ".yml", ".toml", ".xml", ".lua", ".pl", ".r", ".dart"],
  pdf: [".pdf"],
  word: [".doc", ".docx", ".rtf", ".odt"],
  excel: [".xls", ".xlsx", ".csv", ".ods"],
  ppt: [".ppt", ".pptx", ".odp"],
  app: [".exe", ".msi", ".msix", ".dmg", ".pkg", ".apk", ".ipa", ".deb", ".rpm", ".appimage", ".snap", ".flatpak"],
  disk: [".iso", ".img", ".vmdk", ".vhd", ".vhdx", ".qcow2"],
  ebook: [".epub", ".mobi", ".azw", ".azw3", ".fb2", ".cbz", ".cbr"],
  font: [".ttf", ".otf", ".woff", ".woff2", ".eot", ".fon"],
  text: [".txt", ".md", ".markdown", ".log", ".ini", ".cfg", ".conf"],
};

const FILE_TYPE_ICONS = {
  image: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="m21 15-5-5L5 21"/></svg>`,
  video: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="m10 9 5 3-5 3Z"/></svg>`,
  audio: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/></svg>`,
  archive: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M10 3v2h4V3M10 7h4M10 11h4M12 11v6"/><circle cx="12" cy="18" r="1"/></svg>`,
  code: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="m9 13-2 2 2 2M15 13l2 2-2 2"/></svg>`,
  pdf: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="M8 17v-4h1.5a1.25 1.25 0 0 1 0 2.5H8M13 17v-4h1a1.5 1.5 0 0 1 1.5 1.5v1A1.5 1.5 0 0 1 14 17Z"/></svg>`,
  word: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="m7 12 1.5 5 2-4 2 4L16 12"/></svg>`,
  excel: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="M8 12h8v6H8zM8 15h8M12 12v6"/></svg>`,
  ppt: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="M8 17v-5h2a1.5 1.5 0 0 1 0 3H8M14 12v5M14 17h3"/></svg>`,
  text: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="M8 12h8M8 15h8M8 18h5"/></svg>`,
  app: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9h18"/><path d="M12 12v4"/><path d="m10 14.5 2 2 2-2"/></svg>`,
  disk: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/></svg>`,
  ebook: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 19V5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2Z"/><path d="M4 19a2 2 0 0 0 2 2h13"/></svg>`,
  font: `<svg viewBox="0 0 24 24" width="24" height="24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 19 5.5-14h1L17 19"/><path d="M7.3 13.5h7.4"/></svg>`,
};

function getFileIconType(name) {
  const ext = extName(name).toLowerCase();
  if (!ext) return null;
  for (const type in FILE_TYPE_EXTS) {
    if (FILE_TYPE_EXTS[type].includes(ext)) return type;
  }
  return null;
}

const DOC_TYPES = ["word", "excel", "ppt", "pdf", "text"];

function getPathCategory(file) {
  if (file && file.path_type && file.path_type.endsWith("Dir")) return "dir";
  const type = getFileIconType(file && file.name ? file.name : "");
  if (!type) return "other";
  return DOC_TYPES.includes(type) ? "doc" : type;
}

let currentFilter = "all";

function setupDirectorySummary() {
  const paths = (DATA.paths || []).filter(Boolean);
  const currentLabel = DATA.href === "/" ? "全部文件" : DATA.href.split("/").filter(Boolean).pop();
  updatePageMeta(currentLabel || "全部文件", paths.length);
  updateFilterCounts();
}

function updateFilterCounts() {
  const paths = (DATA.paths || []).filter(Boolean);
  const counts = { all: paths.length, dir: 0, doc: 0, other: 0 };
  paths.forEach(file => {
    const category = getPathCategory(file);
    if (category === "dir") counts.dir++;
    else if (category === "doc") counts.doc++;
    else counts.other++;
  });
  document.querySelectorAll("[data-count]").forEach(element => {
    element.textContent = counts[element.dataset.count] || 0;
  });
}

function setupListFilters() {
  document.querySelectorAll(".filter[data-filter]").forEach(button => {
    button.addEventListener("click", () => applyCategoryFilter(button.dataset.filter));
  });
  applyCategoryFilter(currentFilter);
}

function matchesCategory(filter, category) {
  if (filter === "all") return true;
  if (filter === "dir") return category === "dir";
  if (filter === "doc") return category === "doc";
  return category !== "dir" && category !== "doc";
}

function applyCategoryFilter(filter) {
  currentFilter = filter;
  document.querySelectorAll(".filter[data-filter]").forEach(button => {
    const active = button.dataset.filter === filter;
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
  });
  const paths = (DATA.paths || []).filter(Boolean);
  const visiblePaths = paths.filter(file => matchesCategory(filter, getPathCategory(file)));
  const visible = visiblePaths.length;
  const folders = visiblePaths.filter(file => file.path_type.endsWith("Dir")).length;
  document.querySelectorAll(".paths-table tbody tr, .file-grid .file-card").forEach(item => {
    item.classList.toggle("hidden", !matchesCategory(filter, item.dataset.cat));
  });

  const total = paths.length;
  $pathsTable.classList.toggle("hidden", visible === 0);
  $pathsTable.parentElement?.classList.toggle("hidden", visible === 0);
  document.querySelector(".files-head")?.classList.toggle("hidden", visible === 0);
  if (visible > 0) $emptyFolder.classList.add("hidden");
  else renderEmptyFolder(total > 0 ? "该分类下暂无项目" : DIR_EMPTY_NOTE);

}

function updatePageMeta(label) {
  const $title = document.querySelector(".page-title");
  if ($title) $title.textContent = label;
  const heading = document.getElementById("page-heading");
  if (heading) heading.textContent = label ? `目录：${label}` : "文件管理";
  const paths = (DATA.paths || []).filter(Boolean);
  const folders = paths.filter(file => file.path_type.endsWith("Dir")).length;
  const meta = document.querySelector(".page-meta");
  if (!meta) return;
  meta.replaceChildren();
  const summary = document.createElement("span");
  summary.textContent = PARAMS.q ? `找到 ${paths.length} 个匹配项目` : `共 ${paths.length} 项`;
  const detail = document.createElement("span");
  detail.textContent = `${folders} 个文件夹 · ${paths.length - folders} 个文件`;
  meta.append(summary, detail);
  meta.classList.remove("hidden");
}

function getPathSvg(file) {
  if (!file) return `<span class="file-icon">${ICONS.file}</span>`;
  const pathType = typeof file === "string" ? file : file.path_type;
  switch (pathType) {
    case "Dir":
      return `<span class="file-icon fi-dir">${ICONS.dir}</span>`;
    case "SymlinkFile":
      return `<span class="file-icon">${ICONS.symlinkFile}</span>`;
    case "SymlinkDir":
      return `<span class="file-icon fi-dir">${ICONS.symlinkDir}</span>`;
    default: {
      const type = typeof file === "object" && file ? getFileIconType(file.name || "") : null;
      const icon = type ? FILE_TYPE_ICONS[type] : ICONS.file;
      const cls = type ? `file-icon fi-${type}` : "file-icon";
      return `<span class="${cls}">${icon}</span>`;
    }
  }
}

function formatMtime(mtime) {
  if (!mtime) return "";
  const date = new Date(mtime);
  const year = date.getFullYear();
  const month = padZero(date.getMonth() + 1, 2);
  const day = padZero(date.getDate(), 2);
  const hours = padZero(date.getHours(), 2);
  const minutes = padZero(date.getMinutes(), 2);
  return `${year}-${month}-${day} ${hours}:${minutes}`;
}

function padZero(value, size) {
  return ("0".repeat(size) + value).slice(-1 * size);
}

function formatDirSize(size) {
  const num = size >= MAX_SUBPATHS_COUNT ? `>${MAX_SUBPATHS_COUNT - 1}` : `${size}`;
  return ` ${num} 项`;
}

function formatFileSize(size, unit) {
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB', 'PB', 'EB'];
  const numericSize = Number(size);
  if (!Number.isFinite(numericSize) || numericSize < 0) return ["0", "B"];
  let i = unit ? sizes.indexOf(unit) : (numericSize > 0 ? Math.floor(Math.log(numericSize) / Math.log(1024)) : 0);
  i = Math.min(sizes.length - 1, Math.max(0, Number.isFinite(i) && i >= 0 ? i : 0));
  const raw = numericSize / Math.pow(1024, i);
  if (i === 0) return [Math.round(raw), "B"];
  return [raw.toFixed(1), sizes[i]];
}

function formatDuration(seconds) {
  if (!isFinite(seconds) || seconds <= 0) return "--:--";
  seconds = Math.ceil(seconds);
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds - h * 3600) / 60);
  const s = seconds - h * 3600 - m * 60;
  if (h > 0) return `${padZero(h, 2)}:${padZero(m, 2)}:${padZero(s, 2)}`;
  return `${padZero(m, 2)}:${padZero(s, 2)}`;
}

function formatUploadSize(uploaded, total) {
  const unit = formatFileSize(total)[1];
  const [uploadedValue] = formatFileSize(uploaded, unit);
  const [totalValue] = formatFileSize(total, unit);
  return `${uploadedValue}/${totalValue} ${unit}`;
}

function formatPercent(percent) {
  return Math.round(percent) + "%";
}

function encodedStr(rawStr) {
  return rawStr.replace(/[\u00A0-\u9999<>\&]/g, function (i) {
    return '&#' + i.charCodeAt(0) + ';';
  });
}

function rememberToast(message) {
  try { sessionStorage.setItem("dufs:toast", message); } catch {}
}

function friendlyError(err) {
  const message = String(err?.message || "");
  if (err?.name === "AbortError" || /请求超时/.test(message)) return "请求超时，请检查网络后重试";
  if (err instanceof TypeError || /failed to fetch|networkerror|load failed|network request failed/i.test(message)) {
    return "网络连接失败，请检查网络后重试";
  }
  return message || "操作失败，请稍后重试";
}

function redirectToLogin() {
  if (!DATA?.auth || sessionRedirecting) return;
  sessionRedirecting = true;
  openLoginDialog("登录已过期，请重新登录");
}

async function request(url, options = {}) {
  const { timeout = 15000, allowStatuses = [], ...init } = options;
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeout);
  try {
    const res = await fetch(url, {
      ...init,
      credentials: "same-origin",
      signal: controller.signal,
    });
    if (res.status === 401 && DATA?.auth) {
      redirectToLogin();
      const err = new Error("登录已过期，请重新登录后继续");
      err.code = "session-expired";
      throw err;
    }
    if (!res.ok && !allowStatuses.includes(res.status)) await assertResOK(res);
    return res;
  } catch (err) {
    if (err?.name === "AbortError") throw new Error("请求超时，请检查网络后重试");
    if (err instanceof TypeError) throw new Error(friendlyError(err));
    throw err;
  } finally {
    clearTimeout(timer);
  }
}

async function assertResOK(res) {
  if (res.ok) return;
  const code = res.headers.get("x-dufs-error-code");
  const body = (await res.text()).trim();
  const codeMessages = {
    "already-exists": "同名项目已存在，请更换名称",
    "precondition-failed": "同名文件已存在，未覆盖原文件",
    "destination-exists": "目标位置已有同名项目",
    "forbidden": "当前账号没有执行此操作的权限",
    "readonly-descendant": "目录包含只读内容，无法执行此操作",
    "upload-disabled": "上传功能已禁用",
    "delete-disabled": "删除功能已禁用",
  };
  const statusMessages = {
    400: "请求内容无效，请检查后重试",
    403: "当前账号没有执行此操作的权限",
    404: "目标文件或目录不存在",
    405: "当前操作不被允许",
    409: "目标与现有项目冲突",
    412: "文件已被其他操作修改，请刷新后重试",
    413: "文件或请求内容过大",
    429: "操作过于频繁，请稍后重试",
    500: "服务暂时不可用，请稍后重试",
    502: "服务连接异常，请稍后重试",
    503: "服务暂时不可用，请稍后重试",
    504: "服务响应超时，请稍后重试",
  };
  const validBody = body && body.length < 500 && !/^\s*</.test(body) && !/^(Internal Server Error|Bad Request|Not Found|Forbidden)$/i.test(body);
  const err = new Error(codeMessages[code] || (validBody ? body : "") || statusMessages[res.status] || `请求失败（状态码 ${res.status}）`);
  err.code = code;
  err.status = res.status;
  throw err;
}

function getEncoding(contentType) {
  const charset = contentType?.split(";")[1];
  if (/charset/i.test(charset)) {
    let encoding = charset.split("=")[1];
    if (encoding) {
      return encoding.toLowerCase();
    }
  }
  return 'utf-8';
}

// Parsing base64 strings with Unicode characters
function decodeBase64(base64String) {
  const binString = atob(base64String);
  const len = binString.length;
  const bytes = new Uint8Array(len);
  const arr = new Uint32Array(bytes.buffer, 0, Math.floor(len / 4));
  let i = 0;
  for (; i < arr.length; i++) {
    arr[i] = binString.charCodeAt(i * 4) |
      (binString.charCodeAt(i * 4 + 1) << 8) |
      (binString.charCodeAt(i * 4 + 2) << 16) |
      (binString.charCodeAt(i * 4 + 3) << 24);
  }
  for (i = i * 4; i < len; i++) {
    bytes[i] = binString.charCodeAt(i);
  }
  return new TextDecoder().decode(bytes);
}

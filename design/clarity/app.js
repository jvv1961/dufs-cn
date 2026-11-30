const items = [
  { id: "product", kind: "folder", name: "产品设计", children: 8, modified: 6, date: "今天 14:32", bytes: 0 },
  { id: "documents", kind: "folder", name: "项目文档", children: 16, modified: 4, date: "昨天 18:06", bytes: 0 },
  { id: "images", kind: "folder", name: "图片素材", children: 42, modified: 2, date: "10 月 24 日", bytes: 0 },
  { id: "proposal", kind: "pdf", name: "Dufs 产品重构方案.pdf", modified: 5, date: "今天 14:28", bytes: 2516582 },
  { id: "interviews", kind: "doc", name: "用户研究访谈记录.docx", modified: 3, date: "昨天 16:40", bytes: 1887437 },
  { id: "visual", kind: "design", name: "首页视觉探索.fig", modified: 2, date: "10 月 24 日", bytes: 19503514 },
  { id: "config", kind: "code", name: "部署配置.yaml", modified: 1, date: "10 月 23 日", bytes: 3277 },
];

let queue = [
  { name: "品牌视觉源文件.zip", kind: "code", bytes: 10485760, progress: 68 },
  { name: "界面标注.sketch", kind: "design", bytes: 4404019, progress: 0 },
];

const state = { filter: "all", query: "", sort: "modified", direction: "desc", dialogMode: "folder", activeId: null };
const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => [...document.querySelectorAll(selector)];
const fileList = $("#file-list");
const searchInput = $("#search-input");
const itemDialog = $("#item-dialog");
const deleteDialog = $("#delete-dialog");
const typeNames = { folder: "文件夹", pdf: "PDF 文档", doc: "Word 文档", design: "设计文件", code: "YAML 配置文件", file: "文本文件" };
const sortNames = { name: "文件名称", modified: "修改时间", size: "文件大小" };
let toastTimer;

function icon(name, className = "") {
  return `<svg${className ? ` class="${className}"` : ""} aria-hidden="true"><use href="#i-${name}"/></svg>`;
}

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[character]);
}

function formatSize(bytes) {
  if (bytes >= 1048576) return `${(bytes / 1048576).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

function category(item) {
  if (item.kind === "folder") return "folder";
  return ["pdf", "doc", "file"].includes(item.kind) ? "document" : "other";
}

function matches(item) {
  return (state.filter === "all" || category(item) === state.filter) && item.name.toLocaleLowerCase().includes(state.query.toLocaleLowerCase());
}

function sortedItems() {
  const factor = state.direction === "asc" ? 1 : -1;
  return items.filter(matches).sort((a, b) => {
    if ((a.kind === "folder") !== (b.kind === "folder")) return a.kind === "folder" ? -1 : 1;
    if (state.sort === "name") return a.name.localeCompare(b.name, "zh-CN", { numeric: true }) * factor;
    return (a[state.sort] - b[state.sort]) * factor;
  });
}

function itemActions(item) {
  const isFolder = item.kind === "folder";
  const canEdit = ["code", "file"].includes(item.kind);
  return `<div class="row-actions">
    ${isFolder
      ? `<button class="icon-button" type="button" data-action="download" data-tooltip="打包下载" aria-label="打包下载 ${escapeHtml(item.name)}">${icon("download")}</button>`
      : `<button class="icon-button" type="button" data-action="copy" data-tooltip="复制下载链接" aria-label="复制 ${escapeHtml(item.name)} 的下载链接">${icon("link")}</button>
         <button class="icon-button" type="button" data-action="download" data-tooltip="下载文件" aria-label="下载 ${escapeHtml(item.name)}">${icon("download")}</button>`}
    ${canEdit ? `<button class="icon-button" type="button" data-action="edit" data-tooltip="编辑文件" aria-label="编辑 ${escapeHtml(item.name)}">${icon("edit")}</button>` : ""}
    <button class="icon-button" type="button" data-action="rename" data-tooltip="移动 / 重命名" aria-label="移动或重命名 ${escapeHtml(item.name)}">${icon("move")}</button>
    <button class="icon-button danger-icon" type="button" data-action="delete" data-tooltip="删除" aria-label="删除 ${escapeHtml(item.name)}">${icon("trash")}</button>
  </div>`;
}

function renderFiles() {
  const visible = sortedItems();
  fileList.innerHTML = visible.length ? visible.map((item) => {
    const isFolder = item.kind === "folder";
    const subtext = isFolder ? `${item.children || 0} 个项目` : typeNames[item.kind] || "文件";
    return `<tr data-id="${item.id}" data-kind="${item.kind}">
      <td class="file-name"><a class="file-link" href="#${encodeURIComponent(item.name)}" data-action="open" title="${escapeHtml(item.name)}">
        <span class="file-type ${item.kind}">${icon(isFolder ? "folder" : "file")}</span>
        <span class="file-text"><strong>${escapeHtml(item.name)}</strong><small>${subtext}</small></span>
      </a></td>
      <td class="cell-mtime">${item.date}</td><td class="cell-size">${isFolder ? "—" : formatSize(item.bytes)}</td>
      <td class="cell-actions">${itemActions(item)}</td>
    </tr>`;
  }).join("") : `<tr><td class="empty-cell" colspan="4"><div class="empty-state">${icon("search")}<strong>未找到匹配的项目</strong><p>试试其他关键词，或清除当前筛选条件</p><button type="button" data-action="reset">清除搜索与筛选</button></div></td></tr>`;

  const folders = items.filter((item) => item.kind === "folder").length;
  $("#directory-summary").textContent = `${items.length} 个项目 · ${formatSize(items.reduce((total, item) => total + item.bytes, 0))}`;
  $("#folder-summary").textContent = `${folders} 个文件夹 · ${items.length - folders} 个文件`;
  $("#list-summary").textContent = state.query || state.filter !== "all" ? `从 ${items.length} 项中显示 ${visible.length} 项` : `显示全部 ${items.length} 项`;
  $$("[data-count]").forEach((element) => {
    const filter = element.dataset.count;
    element.textContent = filter === "all" ? items.length : items.filter((item) => category(item) === filter).length;
  });
  $$("[data-column]").forEach((header) => {
    if (header.dataset.column === state.sort) header.setAttribute("aria-sort", state.direction === "asc" ? "ascending" : "descending");
    else header.removeAttribute("aria-sort");
  });
  $$("[data-sort]").forEach((button) => {
    const active = button.dataset.sort === state.sort;
    const direction = active ? state.direction : null;
    button.querySelector("use").setAttribute("href", direction ? `#i-arrow-${direction === "asc" ? "up" : "down"}` : "#i-sort");
  });
  $("#sort-label").textContent = sortNames[state.sort];
  $("#sort-toggle use").setAttribute("href", `#i-arrow-${state.direction === "asc" ? "up" : "down"}`);
  $("#sort-toggle").setAttribute("aria-label", `${sortNames[state.sort]}，${state.direction === "asc" ? "升序" : "降序"}，点击切换`);
}

function renderQueue() {
  const active = queue[0];
  $("#transfer-count").textContent = queue.length;
  $("#transfer-count").hidden = queue.length === 0;
  $("#transfer-slot").hidden = queue.length === 0;
  if (!active) {
    setTransferExpanded(false);
    return;
  }
  const progress = active.progress;
  $("#transfer-title").textContent = `${active.progress ? "正在上传" : "等待上传"} ${queue.length} 个文件`;
  $("#transfer-subtitle").textContent = active.progress ? `${formatSize(active.bytes * active.progress / 100)} / ${formatSize(active.bytes)} · 剩余 6 秒` : `${queue.length} 个任务等待开始`;
  $("#transfer-percent").textContent = `${progress}%`;
  $("#summary-progress").setAttribute("aria-valuenow", progress);
  $("#summary-progress > span").style.width = `${progress}%`;
  $("#queue-list").innerHTML = queue.map((file, index) => `<div class="queue-item">
    <span class="file-type ${file.kind}">${icon("file")}</span>
    <div class="queue-main"><div class="queue-name"><strong title="${escapeHtml(file.name)}">${escapeHtml(file.name)}</strong><span>${index === 0 && file.progress ? `上传中 ${file.progress}%` : "等待中"}</span></div>
    <div class="queue-meta">${formatSize(file.bytes)}${index === 0 && file.progress ? " · 8.2 MB/s" : " · 等待前序任务"}</div>
    ${index === 0 ? `<span class="progress-track" role="progressbar" aria-label="${escapeHtml(file.name)} 上传进度" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${file.progress}"><span style="width:${file.progress}%"></span></span>` : ""}</div>
    <button class="queue-cancel" type="button" data-queue-index="${index}" aria-label="取消上传 ${escapeHtml(file.name)}">取消</button>
  </div>`).join("");
}

function setTransferExpanded(expanded) {
  $("#transfer-panel").classList.toggle("expanded", expanded);
  $("#transfer-toggle").setAttribute("aria-expanded", String(expanded));
  $("#transfer-trigger").setAttribute("aria-expanded", String(expanded));
  $("#transfer-detail").hidden = !expanded;
}

function closeMenus() {
  $$(".popover").forEach((menu) => { menu.hidden = true; });
  $$("[aria-controls='new-menu'], [aria-controls='account-menu']").forEach((button) => button.setAttribute("aria-expanded", "false"));
}

function toggleMenu(button, menu) {
  const shouldOpen = menu.hidden;
  closeMenus();
  if (shouldOpen) {
    menu.hidden = false;
    button.setAttribute("aria-expanded", "true");
  }
}

function toast(message) {
  clearTimeout(toastTimer);
  $("#toast-message").textContent = message;
  $("#toast").hidden = false;
  toastTimer = setTimeout(() => { $("#toast").hidden = true; }, 3600);
}

function resetFilters() {
  state.filter = "all";
  state.query = "";
  searchInput.value = "";
  $(".search").classList.remove("has-query");
  $("#clear-search").hidden = true;
  $$("[data-filter]").forEach((button) => {
    const active = button.dataset.filter === "all";
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
  });
  renderFiles();
}

function openItemDialog(mode, item = null) {
  closeMenus();
  state.dialogMode = mode;
  state.activeId = item?.id || null;
  const isRename = mode === "rename";
  const isFolder = mode === "folder";
  $("#item-dialog-title").textContent = isRename ? "移动 / 重命名" : isFolder ? "新建文件夹" : "新建文件";
  $("#item-dialog-description").textContent = isRename ? "修改项目名称，或输入一个新的目标路径" : `在“设计资源”中创建一个新的${isFolder ? "文件夹" : "文本文件"}`;
  $("#item-name-label").textContent = isRename ? "目标路径" : isFolder ? "文件夹名称" : "文件名称";
  $("#item-dialog-icon use").setAttribute("href", isFolder ? "#i-folder-plus" : "#i-file-plus");
  $("#item-submit").textContent = isRename ? "保存" : "创建";
  $("#item-name").value = isRename ? `/工作空间/设计资源/${item.name}` : "";
  $("#item-name").placeholder = isFolder ? "例如：品牌素材" : "例如：说明.txt";
  $("#item-name").classList.remove("invalid");
  $("#item-error").hidden = true;
  itemDialog.showModal();
  $("#item-name").focus();
  if (isRename) $("#item-name").setSelectionRange($("#item-name").value.lastIndexOf("/") + 1, $("#item-name").value.length);
}

function openDeleteDialog(item) {
  closeMenus();
  state.activeId = item.id;
  $("#delete-name").textContent = item.name;
  $("#delete-description").textContent = item.kind === "folder" ? "文件夹中的所有内容也将被永久删除，且无法撤销。" : "此操作将永久删除该文件，且无法撤销。";
  $("#delete-path").textContent = `/工作空间/设计资源/${item.name}`;
  deleteDialog.showModal();
}

fileList.addEventListener("click", async (event) => {
  const action = event.target.closest("[data-action]");
  if (!action) return;
  event.preventDefault();
  if (action.dataset.action === "reset") {
    resetFilters();
    return;
  }
  const row = action.closest("tr[data-id]");
  const item = items.find((entry) => entry.id === row?.dataset.id);
  if (!item) return;
  switch (action.dataset.action) {
    case "open":
      toast(`视觉原型：打开「${item.name}」`);
      break;
    case "download":
      toast(`视觉原型：${item.kind === "folder" ? "打包" : "下载"}「${item.name}」`);
      break;
    case "copy": {
      closeMenus();
      const url = new URL(`./shared/${encodeURIComponent(item.name)}`, location.href).href;
      try {
        await navigator.clipboard.writeText(url);
        toast("已复制示例下载链接");
      } catch {
        toast("复制失败，请检查浏览器的剪贴板权限");
      }
      break;
    }
    case "edit":
      toast(`视觉原型：编辑「${item.name}」`);
      break;
    case "rename":
      openItemDialog("rename", item);
      break;
    case "delete":
      openDeleteDialog(item);
      break;
  }
});

$$("[data-filter]").forEach((button) => button.addEventListener("click", () => {
  state.filter = button.dataset.filter;
  $$("[data-filter]").forEach((element) => {
    const active = element === button;
    element.classList.toggle("active", active);
    element.setAttribute("aria-pressed", String(active));
  });
  renderFiles();
}));

searchInput.addEventListener("input", () => {
  state.query = searchInput.value.trim();
  $(".search").classList.toggle("has-query", Boolean(state.query));
  $("#clear-search").hidden = !state.query;
  renderFiles();
});
$("#clear-search").addEventListener("click", () => {
  resetFilters();
  searchInput.focus();
});

$$("[data-sort]").forEach((button) => button.addEventListener("click", () => {
  if (state.sort === button.dataset.sort) state.direction = state.direction === "asc" ? "desc" : "asc";
  else {
    state.sort = button.dataset.sort;
    state.direction = state.sort === "name" ? "asc" : "desc";
  }
  renderFiles();
}));
$("#sort-toggle").addEventListener("click", () => {
  state.direction = state.direction === "asc" ? "desc" : "asc";
  renderFiles();
});

$("#new-menu-button").addEventListener("click", () => toggleMenu($("#new-menu-button"), $("#new-menu")));
$("#account-button").addEventListener("click", () => toggleMenu($("#account-button"), $("#account-menu")));
$$("[data-create]").forEach((button) => button.addEventListener("click", () => openItemDialog(button.dataset.create)));
$("[data-action='logout']").addEventListener("click", () => {
  closeMenus();
  toast("视觉原型：此处将退出管理员账户");
});

$("#transfer-toggle").addEventListener("click", () => {
  closeMenus();
  setTransferExpanded(!$("#transfer-panel").classList.contains("expanded"));
});
$("#transfer-trigger").addEventListener("click", () => {
  if (!queue.length) {
    toast("暂无上传任务");
    return;
  }
  closeMenus();
  setTransferExpanded(!$("#transfer-panel").classList.contains("expanded"));
});
$("#queue-list").addEventListener("click", (event) => {
  const button = event.target.closest("[data-queue-index]");
  if (!button) return;
  const [removed] = queue.splice(Number(button.dataset.queueIndex), 1);
  renderQueue();
  toast(`已取消「${removed.name}」的示例上传任务`);
});

function addUploadFiles(selected) {
  if (!selected.length) return;
  queue.push(...selected.map((file) => ({ name: file.name, kind: "file", bytes: file.size, progress: 0 })));
  renderQueue();
  setTransferExpanded(true);
  toast(`已加入 ${selected.length} 个本地上传演示任务，不会发送到服务器`);
  $("#upload-input").value = "";
}

$("#upload-button").addEventListener("click", () => $("#upload-input").click());
$("#upload-input").addEventListener("change", () => addUploadFiles([...$("#upload-input").files]));

let dragDepth = 0;
const browserPanel = $(".browser");
const hasFiles = (event) => event.dataTransfer?.types.includes("Files");
browserPanel.addEventListener("dragenter", (event) => {
  if (!hasFiles(event)) return;
  event.preventDefault();
  dragDepth += 1;
  browserPanel.classList.add("is-dragging");
});
browserPanel.addEventListener("dragover", (event) => {
  if (hasFiles(event)) event.preventDefault();
});
browserPanel.addEventListener("dragleave", (event) => {
  if (!hasFiles(event)) return;
  dragDepth = Math.max(0, dragDepth - 1);
  if (!dragDepth) browserPanel.classList.remove("is-dragging");
});
browserPanel.addEventListener("drop", (event) => {
  if (!hasFiles(event)) return;
  event.preventDefault();
  event.stopPropagation();
  dragDepth = 0;
  browserPanel.classList.remove("is-dragging");
  addUploadFiles([...event.dataTransfer.files]);
});
document.addEventListener("dragover", (event) => {
  if (hasFiles(event)) event.preventDefault();
});
document.addEventListener("drop", (event) => {
  if (hasFiles(event)) event.preventDefault();
});
$("#archive-button").addEventListener("click", () => toast("视觉原型：将当前目录打包为 ZIP 下载"));

itemDialog.addEventListener("close", () => { state.activeId = null; });
$("#item-form").addEventListener("submit", (event) => {
  event.preventDefault();
  const value = $("#item-name").value.trim();
  const name = value.split("/").filter(Boolean).at(-1) || "";
  const duplicate = items.some((item) => item.name.toLocaleLowerCase() === name.toLocaleLowerCase() && item.id !== state.activeId);
  let error = "";
  if (!name || [".", ".."].includes(name)) error = state.dialogMode === "rename" ? "请输入有效的目标路径" : "请输入名称";
  else if (state.dialogMode !== "rename" && /[/\\]/.test(value)) error = "名称不能包含 / 或 \\";
  else if (duplicate) error = "当前目录已存在同名项目";
  if (error) {
    $("#item-error").textContent = error;
    $("#item-error").hidden = false;
    $("#item-name").classList.add("invalid");
    $("#item-name").focus();
    return;
  }
  if (state.dialogMode === "rename") {
    const item = items.find((entry) => entry.id === state.activeId);
    if (item) item.name = name;
    toast("已更新示例项目的目标路径");
  } else {
    const folder = state.dialogMode === "folder";
    items.unshift({ id: `item-${Date.now()}`, kind: folder ? "folder" : "file", name, children: 0, modified: 7, date: "刚刚", bytes: 0 });
    toast(`已在示例列表创建「${name}」`);
  }
  itemDialog.close();
  renderFiles();
});
$("#item-name").addEventListener("input", () => {
  $("#item-error").hidden = true;
  $("#item-name").classList.remove("invalid");
});

$("#delete-confirm").addEventListener("click", () => {
  const index = items.findIndex((item) => item.id === state.activeId);
  if (index < 0) return;
  const [removed] = items.splice(index, 1);
  deleteDialog.close();
  renderFiles();
  toast(`已从示例列表删除「${removed.name}」`);
});
$$("[data-close-dialog]").forEach((button) => button.addEventListener("click", () => button.closest("dialog").close()));
$$("dialog").forEach((dialog) => dialog.addEventListener("click", (event) => {
  if (event.target !== dialog) return;
  const bounds = dialog.getBoundingClientRect();
  if (event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top || event.clientY > bounds.bottom) dialog.close();
}));

document.addEventListener("click", (event) => {
  if (!event.target.closest(".popover, [aria-controls='new-menu'], [aria-controls='account-menu']")) closeMenus();
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") closeMenus();
  if (event.key === "/" && !event.ctrlKey && !event.metaKey && !event.altKey && !["INPUT", "TEXTAREA"].includes(document.activeElement.tagName)) {
    event.preventDefault();
    searchInput.focus();
    searchInput.select();
  }
});
$("#toast-close").addEventListener("click", () => {
  clearTimeout(toastTimer);
  $("#toast").hidden = true;
});

renderFiles();
renderQueue();

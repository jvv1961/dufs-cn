import os
import socket
import subprocess
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent
WORKSPACE = ROOT.parent.parent
DUFS = WORKSPACE / "target" / "debug" / "dufs.exe"
ASSETS = WORKSPACE / "assets"
CHROME = Path("C:/Program Files/Google/Chrome/Application/chrome.exe")
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def api_text(url):
    parts = urllib.parse.urlsplit(url)
    url = urllib.parse.urlunsplit((parts.scheme, parts.netloc, urllib.parse.quote(parts.path, safe="/%"), parts.query, parts.fragment))
    with OPENER.open(url, timeout=5) as response:
        return response.read().decode("utf-8")


def start_server(root, flags, processes):
    port = free_port()
    asset_args = [] if os.environ.get("DUFS_EMBEDDED") else ["--assets", str(ASSETS)]
    command = [
        str(DUFS), str(root), "--bind", "127.0.0.1", "--port", str(port),
        *asset_args, *flags,
    ]
    process = subprocess.Popen(
        command,
        cwd=WORKSPACE,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )
    processes.append(process)
    url = f"http://127.0.0.1:{port}/"
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(process.stdout.read())
        try:
            with OPENER.open(url, timeout=1):
                return url
        except urllib.error.HTTPError as error:
            if error.code == 401:
                return url
        except urllib.error.URLError:
            time.sleep(.1)
    raise RuntimeError(f"Server did not start: {url}")


def rows(page):
    return page.locator(".paths-table tbody tr:not(.hidden)")


def wait_rows(page, count):
    page.wait_for_function("count => document.querySelectorAll('.paths-table tbody tr').length === count", arg=count, timeout=15000)


def row(page, name):
    return page.locator(".paths-table tbody tr", has_text=name)


def action(page, name, operation):
    row(page, name).locator(f"[data-action='{operation}']").click()


def go_home(page, count):
    page.locator(".head-brand").click()
    wait_rows(page, count)


def new_context(browser, errors, width=1440, height=900, credentials=None):
    options = {
        "viewport": {"width": width, "height": height},
        "device_scale_factor": 1,
        "permissions": ["clipboard-read", "clipboard-write"],
    }
    if width <= 640:
        options.update({"is_mobile": True, "has_touch": True})
    if credentials:
        options["http_credentials"] = credentials
    context = browser.new_context(**options)
    page = context.new_page()
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("dialog", lambda dialog: (errors.append(f"Unexpected dialog: {dialog.message}"), dialog.dismiss()))
    return context, page


def assert_layout(page):
    result = page.evaluate("""() => {
        const actions = [...document.querySelectorAll('.paths-table .action-btn')].map(element => {
            const bounds = element.getBoundingClientRect();
            return {left: bounds.left, right: bounds.right, visible: element.getClientRects().length > 0};
        });
        return {
            overflow: document.documentElement.scrollWidth > innerWidth,
            title: document.querySelector('.page-title')?.textContent,
            actions,
        };
    }""")
    assert not result["overflow"], result
    assert all(item["left"] >= 0 and item["right"] <= page.viewport_size["width"] for item in result["actions"] if item["visible"]), result


def main():
    errors = []
    processes = []
    if not DUFS.exists():
        raise RuntimeError(f"Build the current UI first: {DUFS}")
    (WORKSPACE / "target" / "tmp").mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="clarity-live-", dir=WORKSPACE / "target" / "tmp") as temp:
        root = Path(temp)
        (root / "项目文档").mkdir()
        (root / "项目文档" / "readme.txt").write_text("项目说明\n", encoding="utf-8")
        (root / "说明.txt").write_text("Dufs 澄空界面验证\n", encoding="utf-8")
        (root / "配置.yaml").write_text("server:\n  port: 5000\n", encoding="utf-8")
        (root / "文档.md").write_text("# 文件预览\n\n用于验证文本编辑。\n", encoding="utf-8")

        base = start_server(root, ["--allow-all"], processes)
        readonly = start_server(root, [], processes)
        failure = start_server(root, ["--allow-upload", "--allow-search", "--allow-archive"], processes)
        auth = start_server(root, ["--allow-all", "--auth", "admin:adminpass@/:rw"], processes)

        try:
            with sync_playwright() as p:
                browser = p.chromium.launch(executable_path=str(CHROME) if CHROME.exists() else None, headless=True)
                try:
                    context, page = new_context(browser, errors)
                    page.goto(base, wait_until="networkidle")
                    wait_rows(page, 4)
                    assert page.locator(".rail").count() == 0
                    assert page.locator("[data-action='more']").count() == 0
                    assert row(page, "配置.yaml").locator(".action-btn").count() == 5
                    assert_layout(page)
                    page.screenshot(path=str(ROOT / "live-desktop.png"))

                    page.locator("[data-filter='dir']").click()
                    assert rows(page).count() == 1
                    page.locator("[data-filter='doc']").click()
                    assert rows(page).count() == 2
                    page.locator("[data-filter='other']").click()
                    assert rows(page).count() == 1
                    page.locator("[data-filter='all']").click()
                    assert rows(page).count() == 4

                    page.locator("#new-menu-button").click()
                    page.locator(".new-folder").click()
                    page.locator("#item-dialog-input").fill("临时资料")
                    page.locator("#item-dialog-submit").click()
                    page.wait_for_function("document.querySelector('.page-title')?.textContent === '临时资料'")
                    assert page.locator(".empty-folder").is_visible()
                    go_home(page, 5)

                    page.locator("#new-menu-button").click()
                    page.locator(".new-file").click()
                    page.locator("#item-dialog-input").fill("临时说明.txt")
                    page.locator("#item-dialog-submit").click()
                    page.wait_for_selector("#editor:not(.hidden)")
                    assert page.url.endswith("?edit")
                    page.locator("#editor").fill("第一版内容\n第二行内容\n")
                    with page.expect_navigation(wait_until="load"):
                        page.locator(".save-btn").click()
                    assert page.locator("#editor").input_value() == "第一版内容\n第二行内容\n"
                    assert api_text(urllib.parse.urljoin(base, "临时说明.txt")) == "第一版内容\n第二行内容\n"
                    go_home(page, 6)

                    action(page, "临时说明.txt", "rename")
                    page.locator("#item-dialog-input").fill("/配置.yaml")
                    page.locator("#item-dialog-submit").click()
                    page.wait_for_selector("#delete-dialog[open]")
                    assert page.locator("#delete-dialog-title").inner_text() == "目标已存在"
                    page.locator("#delete-dialog-cancel").click()
                    assert row(page, "配置.yaml").count() == 1
                    action(page, "临时说明.txt", "rename")
                    page.locator("#item-dialog-input").fill("/临时说明-已重命名.txt")
                    with page.expect_navigation(wait_until="load"):
                        page.locator("#item-dialog-submit").click()
                    assert row(page, "临时说明-已重命名.txt").count() == 1
                    assert row(page, "临时说明.txt").count() == 0

                    page.locator("#file").set_input_files({"name": "上传示例.txt", "mimeType": "text/plain", "buffer": b"live upload\n" * 2000})
                    page.wait_for_function("document.querySelector('#transfer-title').textContent === '上传完成'")
                    assert page.locator("#transfer-percent").inner_text() == "100%"
                    page.locator("#transfer-toggle").click()
                    assert page.locator("#transfer-detail").is_visible()
                    assert page.locator(".uploader .status-ok").count() == 1
                    wait_rows(page, 7)
                    page.screenshot(path=str(ROOT / "live-upload.png"))
                    assert api_text(urllib.parse.urljoin(base, "上传示例.txt")) == "live upload\n" * 2000

                    action(page, "上传示例.txt", "delete")
                    assert "上传示例.txt" in page.locator("#delete-path").inner_text()
                    page.locator("#delete-dialog-cancel").click()
                    assert row(page, "上传示例.txt").count() == 1
                    action(page, "上传示例.txt", "delete")
                    page.locator("#delete-confirm").click()
                    page.wait_for_function("![...document.querySelectorAll('.paths-table tbody tr')].some(row => row.textContent.includes('上传示例.txt'))")
                    try:
                        api_text(urllib.parse.urljoin(base, "上传示例.txt"))
                        raise AssertionError("Deleted file is still available")
                    except urllib.error.HTTPError as error:
                        assert error.code == 404

                    action(page, "配置.yaml", "copy")
                    page.wait_for_function("document.querySelector('#toast-message').textContent.includes('已复制')")
                    assert "token=" not in page.evaluate("navigator.clipboard.readText()")
                    page.locator("#toast-close").click()

                    page.locator("#search").fill("配置")
                    with page.expect_navigation(wait_until="load"):
                        page.locator("#search").press("Enter")
                    assert rows(page).count() == 1
                    with page.expect_navigation(wait_until="load"):
                        page.locator(".search-clear").click()
                    wait_rows(page, 6)
                    page.locator("#search").fill("没有这个项目")
                    with page.expect_navigation(wait_until="load"):
                        page.locator("#search").press("Enter")
                    assert "未找到匹配结果" in page.locator(".empty-folder").inner_text()
                    with page.expect_navigation(wait_until="load"):
                        page.locator(".search-clear").click()
                    wait_rows(page, 6)
                    page.keyboard.press("/")
                    assert page.evaluate("document.activeElement.id") == "search"

                    with page.expect_navigation(wait_until="load"):
                        page.locator("#sort-toggle").click()
                    assert "order=desc" in page.url
                    assert page.locator("th[data-column='name'], th.cell-name[aria-sort]").first.get_attribute("aria-sort") == "descending"
                    with page.expect_navigation(wait_until="load"):
                        page.locator("th.cell-mtime a").click()
                    assert page.locator("#sort-label").inner_text() == "修改时间"
                    context.close()

                    mobile_context, mobile = new_context(browser, errors, width=390, height=844)
                    mobile.goto(base, wait_until="networkidle")
                    wait_rows(mobile, 6)
                    for width in [390, 360, 320]:
                        mobile.set_viewport_size({"width": width, "height": 844})
                        assert_layout(mobile)
                        assert row(mobile, "配置.yaml").locator(".action-btn").count() == 5
                        assert all(button.is_visible() for button in row(mobile, "配置.yaml").locator(".action-btn").all())
                    mobile.set_viewport_size({"width": 390, "height": 844})
                    mobile.screenshot(path=str(ROOT / "live-mobile.png"), full_page=True)
                    mobile_context.close()

                    readonly_context, readonly_page = new_context(browser, errors)
                    readonly_page.goto(readonly, wait_until="networkidle")
                    wait_rows(readonly_page, 6)
                    assert readonly_page.locator(".create-wrap").is_hidden()
                    assert readonly_page.locator(".upload-file").is_hidden()
                    assert readonly_page.locator(".searchbar").is_hidden()
                    assert readonly_page.locator("[data-action='rename']").count() == 0
                    assert readonly_page.locator("[data-action='delete']").count() == 0
                    assert row(readonly_page, "配置.yaml").locator("[data-action='view']").count() == 1
                    readonly_page.goto(urllib.parse.urljoin(readonly, "配置.yaml?view"), wait_until="networkidle")
                    assert readonly_page.locator("#editor").get_attribute("readonly") is not None
                    assert readonly_page.locator(".save-btn").is_hidden()
                    readonly_context.close()

                    auth_context, auth_page = new_context(browser, errors, credentials={"username": "admin", "password": "adminpass"})
                    auth_page.goto(auth, wait_until="networkidle")
                    wait_rows(auth_page, 6)
                    assert auth_page.locator(".account-wrap").is_visible()
                    assert auth_page.locator(".admin-users").is_visible()
                    assert auth_page.locator(".admin-users").get_attribute("href").endswith("__dufs_admin__")
                    auth_page.locator("#account-button").click()
                    assert auth_page.locator(".logout-btn").is_visible()
                    auth_page.locator("#account-button").click()
                    action(auth_page, "配置.yaml", "copy")
                    auth_page.wait_for_function("document.querySelector('#toast-message').textContent.includes('已复制')")
                    assert "token=" in auth_page.evaluate("navigator.clipboard.readText()")
                    auth_context.close()

                    failure_context, failure_page = new_context(browser, errors)
                    failure_page.goto(failure, wait_until="networkidle")
                    wait_rows(failure_page, 6)
                    failure_page.locator("#file").set_input_files({"name": "配置.yaml", "mimeType": "text/yaml", "buffer": b"must fail\n"})
                    failure_page.wait_for_function("document.querySelector('#transfer-title').textContent.includes('失败')")
                    failure_page.locator("#transfer-toggle").click()
                    assert "不允许覆盖已有文件" in failure_page.locator(".status-err").get_attribute("title")
                    assert failure_page.locator(".retry-btn").is_visible()
                    failure_page.locator(".retry-btn").click()
                    failure_page.wait_for_function("Uploader.runnings === 0 && Uploader.tasks[0].uiState === 'error'")
                    failure_context.close()

                    assert not errors, errors
                    print("OK real UI: rendering, filters, create, edit/save, rename, overwrite confirmation")
                    print("OK real HTTP: upload, progress, download link, delete confirmation and DELETE")
                    print("OK states: search, sort, readonly, authenticated account/token, failure and retry")
                    print("OK responsive: 320px, 360px, 390px and 1440px; all actions visible")
                finally:
                    browser.close()
        except Exception:
            print(f"Browser errors: {errors}", flush=True)
            raise
        finally:
            for process in reversed(processes):
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait(timeout=5)


if __name__ == "__main__":
    main()

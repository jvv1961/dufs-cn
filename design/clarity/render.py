from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parent
CHROME = Path("C:/Program Files/Google/Chrome/Application/chrome.exe")


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, format, *args):
        pass


def open_page(browser, origin, errors, width=1440, height=900, mobile=False):
    context = browser.new_context(
        viewport={"width": width, "height": height},
        device_scale_factor=1,
        is_mobile=mobile,
        has_touch=mobile,
        permissions=["clipboard-read", "clipboard-write"],
    )
    page = context.new_page()
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.goto(f"{origin}/clarity/index.html", wait_until="networkidle")
    return page, context


def assert_layout(page):
    result = page.evaluate("""() => {
        const footer = document.querySelector('.file-footer').getBoundingClientRect();
        const queue = document.querySelector('#transfer-panel').getBoundingClientRect();
        const styles = getComputedStyle(document.documentElement);
        const rgb = value => value.trim().replace('#', '').match(/.{2}/g).map(x => parseInt(x, 16) / 255);
        const luminance = value => rgb(value).map(x => x <= .04045 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4).reduce((sum, x, i) => sum + x * [.2126, .7152, .0722][i], 0);
        const contrast = (foreground, background) => {
            const values = [luminance(foreground), luminance(background)].sort((a, b) => a - b);
            return (values[1] + .05) / (values[0] + .05);
        };
        return {
            horizontalOverflow: document.documentElement.scrollWidth > innerWidth,
            queueBelowList: footer.bottom <= queue.top + 1,
            queueInsideViewport: queue.left >= 0 && queue.right <= innerWidth,
            mutedOnCanvas: contrast(styles.getPropertyValue('--muted'), styles.getPropertyValue('--canvas')),
            mutedOnSurface: contrast(styles.getPropertyValue('--muted'), styles.getPropertyValue('--surface')),
            accentOnSoft: contrast(styles.getPropertyValue('--accent'), styles.getPropertyValue('--accent-soft')),
            missingIcons: [...document.querySelectorAll('use')].filter(node => !document.querySelector(node.getAttribute('href'))).length,
        };
    }""")
    assert not result["horizontalOverflow"], result
    assert result["queueBelowList"], result
    assert result["queueInsideViewport"], result
    assert result["mutedOnCanvas"] >= 4.5, result
    assert result["mutedOnSurface"] >= 4.5, result
    assert result["accentOnSoft"] >= 4.5, result
    assert result["missingIcons"] == 0, result


def main():
    handler = partial(QuietHandler, directory=str(ROOT.parent))
    server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    origin = f"http://127.0.0.1:{server.server_port}"
    errors = []

    try:
        with sync_playwright() as p:
            browser = p.chromium.launch(executable_path=str(CHROME) if CHROME.exists() else None, headless=True)
            try:
                page, context = open_page(browser, origin, errors)
                assert page.locator("#file-list tr[data-id]").count() == 7
                assert page.locator("[data-action='more']").count() == 0
                assert page.locator("tr[data-id='product'] .row-actions button").count() == 3
                assert page.locator("tr[data-id='proposal'] .row-actions button").count() == 4
                assert page.locator("tr[data-id='config'] .row-actions button").count() == 5
                assert page.locator("#transfer-percent").inner_text() == "68%"
                assert_layout(page)
                page.screenshot(path=str(ROOT / "desktop.png"))

                page.locator("#transfer-toggle").click()
                assert page.locator("#transfer-detail").is_visible()
                assert page.locator(".queue-item").count() == 2
                panel = page.locator("#transfer-panel").bounding_box()
                assert panel["y"] >= 0 and panel["y"] + panel["height"] <= 900
                page.screenshot(path=str(ROOT / "upload.png"))
                page.locator("#transfer-toggle").click()

                page.locator("#new-menu-button").click()
                assert page.locator("#new-menu").is_visible()
                page.locator("[data-create='folder']").click()
                assert page.locator("#item-dialog").is_visible()
                page.locator("#item-name").fill("品牌素材")
                page.locator("#item-submit").click()
                assert page.locator("#file-list tr[data-id]").count() == 8
                assert page.locator("#file-list").get_by_text("品牌素材", exact=True).count() == 1

                page.locator("#new-menu-button").click()
                page.locator("[data-create='folder']").click()
                page.locator("#item-name").fill("品牌素材")
                page.locator("#item-submit").click()
                assert "同名" in page.locator("#item-error").inner_text()
                page.keyboard.press("Escape")

                created = page.locator("#file-list tr", has_text="品牌素材")
                created.locator("[data-action='delete']").click()
                assert page.locator("#delete-dialog").is_visible()
                assert page.locator("#delete-name").inner_text() == "品牌素材"
                page.locator("#delete-confirm").click()
                assert page.locator("#file-list tr[data-id]").count() == 7

                page.locator("[data-filter='folder']").click()
                assert page.locator("#file-list tr[data-id]").count() == 3
                page.locator("[data-filter='all']").click()
                page.locator("#search-input").fill("没有这个项目")
                assert page.locator(".empty-state").is_visible()
                page.locator("[data-action='reset']").click()
                assert page.locator("#file-list tr[data-id]").count() == 7
                page.keyboard.press("/")
                assert page.evaluate("document.activeElement.id") == "search-input"

                page.locator("[data-sort='name']").click()
                assert page.locator("[data-column='name']").get_attribute("aria-sort") == "ascending"
                page.locator("#sort-toggle").click()
                assert page.locator("[data-column='name']").get_attribute("aria-sort") == "descending"
                page.locator("[data-sort='modified']").click()
                assert page.locator("[data-column='modified']").get_attribute("aria-sort") == "descending"

                row = page.locator("tr[data-id='proposal']")
                row.locator("[data-action='delete']").click()
                assert page.locator("#delete-name").inner_text() == "Dufs 产品重构方案.pdf"
                page.keyboard.press("Escape")
                assert page.locator("#file-list tr[data-id]").count() == 7
                row.locator(".row-actions [data-action='copy']").click()
                page.wait_for_function("document.querySelector('#toast-message').textContent.includes('复制')", timeout=5000)
                message = page.locator("#toast-message").inner_text()
                assert "已复制" in message, message
                assert "shared" in page.evaluate("navigator.clipboard.readText()")
                page.locator("#toast-close").click()

                last_row = page.locator("tr[data-id='config']")
                for action in ["copy", "download", "edit", "rename", "delete"]:
                    button = last_row.locator(f"[data-action='{action}']")
                    assert button.is_visible(), action
                    bounds = button.bounding_box()
                    assert bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= 1440, (action, bounds)
                last_row.locator("[data-action='edit']").click()
                assert "编辑" in page.locator("#toast-message").inner_text()
                page.locator("#toast-close").click()
                last_row.locator("[data-action='rename']").click()
                assert page.locator("#item-dialog").is_visible()
                assert page.locator("#item-name").input_value().endswith("部署配置.yaml")
                page.keyboard.press("Escape")
                last_row.locator("[data-action='delete']").click()
                assert page.locator("#delete-name").inner_text() == "部署配置.yaml"
                page.keyboard.press("Escape")

                page.locator("#transfer-toggle").click()
                page.locator("[data-queue-index='0']").click()
                assert page.locator(".queue-item").count() == 1
                page.locator("[data-queue-index='0']").click()
                assert page.locator("#transfer-slot").is_hidden()
                page.locator("#upload-input").set_input_files({"name": "demo.txt", "mimeType": "text/plain", "buffer": b"demo"})
                assert page.locator(".queue-item").count() == 1
                assert "不会发送到服务器" in page.locator("#toast-message").inner_text()
                page.locator("[data-queue-index='0']").click()
                page.evaluate("""() => {
                    const transfer = new DataTransfer();
                    transfer.items.add(new File(['demo'], 'drop-demo.txt', {type: 'text/plain'}));
                    const panel = document.querySelector('.browser');
                    for (const type of ['dragenter', 'dragover', 'drop']) {
                        panel.dispatchEvent(new DragEvent(type, {dataTransfer: transfer, bubbles: true, cancelable: true}));
                    }
                }""")
                assert page.locator(".queue-item").count() == 1
                assert "is-dragging" not in (page.locator(".browser").get_attribute("class") or "")
                context.close()

                mobile, mobile_context = open_page(browser, origin, errors, width=390, height=844, mobile=True)
                assert mobile.locator("#file-list tr[data-id]").count() == 7
                assert mobile.locator("[data-action='more']").count() == 0
                assert_layout(mobile)
                assert mobile.evaluate("getComputedStyle(document.querySelector('.col-mtime')).display") == "none"
                assert mobile.locator("th[data-column='modified']").is_hidden()
                assert mobile.locator("td.cell-mtime").first.is_hidden()
                for width in [390, 360, 320]:
                    mobile.set_viewport_size({"width": width, "height": 844})
                    assert_layout(mobile)
                    assert mobile.locator("tr[data-id='product'] .file-text strong").evaluate("element => element.scrollWidth <= element.clientWidth")
                    assert mobile.locator("tr[data-id='product'] .file-text small").evaluate("element => element.scrollWidth <= element.clientWidth")
                    for action in ["copy", "download", "edit", "rename", "delete"]:
                        button = mobile.locator(f"tr[data-id='config'] [data-action='{action}']")
                        assert button.is_visible(), (width, action)
                        bounds = button.bounding_box()
                        assert bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= width, (width, action, bounds)
                    for button in mobile.locator(".page-actions > .button, .page-actions .create-wrap > .button").all():
                        bounds = button.bounding_box()
                        assert bounds["x"] >= 0 and bounds["x"] + bounds["width"] <= width, (width, bounds)
                mobile.set_viewport_size({"width": 390, "height": 844})
                mobile.screenshot(path=str(ROOT / "mobile.png"), full_page=True)
                mobile.locator("#new-menu-button").click()
                menu = mobile.locator("#new-menu").bounding_box()
                assert menu["x"] >= 0 and menu["x"] + menu["width"] <= 390
                mobile.keyboard.press("Escape")
                mobile.locator("#account-button").click()
                assert mobile.locator("#account-menu").is_visible()
                mobile_context.close()
                assert not errors, errors
                print("OK desktop.png: 1440x900, readable palette, no overflow")
                print("OK upload.png: sequential queue, progress and expanded panel")
                print("OK mobile.png: 390px responsive layout and menus")
                print("OK interactions: create, duplicate validation, delete, filter, empty search, sort, shortcut, copy, cancel and drop")
            finally:
                browser.close()
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


if __name__ == "__main__":
    main()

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


def main():
    pages = sorted(ROOT.glob("[0-9][0-9]-*.html"))
    if len(pages) != 10:
        raise RuntimeError(f"Expected 10 concepts, found {len(pages)}")

    handler = partial(QuietHandler, directory=str(ROOT))
    server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    origin = f"http://127.0.0.1:{server.server_port}"

    try:
        with sync_playwright() as p:
            executable = str(CHROME) if CHROME.exists() else None
            browser = p.chromium.launch(executable_path=executable, headless=True)
            try:
                for source in pages:
                    page = browser.new_page(
                        viewport={"width": 1440, "height": 900},
                        device_scale_factor=1,
                    )
                    errors = []
                    page.on("pageerror", lambda error: errors.append(str(error)))
                    page.goto(f"{origin}/{source.name}", wait_until="networkidle")
                    page.screenshot(path=str(source.with_suffix(".png")))
                    result = page.evaluate("""() => {
                        const footer = document.querySelector('.footer').getBoundingClientRect();
                        const table = document.querySelector('.file-panel').getBoundingClientRect();
                        const toolbar = document.querySelector('.toolbar').getBoundingClientRect();
                        const inspector = document.querySelector('.inspector');
                        const inspectorBox = inspector?.getClientRects().length
                            ? inspector.getBoundingClientRect()
                            : null;
                        return {
                            title: document.title,
                            rows: document.querySelectorAll('.file-row').length,
                            horizontalOverflow: document.documentElement.scrollWidth > innerWidth,
                            footerVisible: footer.top >= 0 && footer.bottom <= innerHeight,
                            tableVisible: table.left >= 0 && table.right <= innerWidth,
                            inspectorAligned: !inspectorBox || (
                                Math.abs(toolbar.right - table.right) <= 1 &&
                                Math.abs(toolbar.top - inspectorBox.top) <= 1
                            ),
                        };
                    }""")
                    assert result["rows"] == 7, (source.name, result)
                    assert not result["horizontalOverflow"], (source.name, result)
                    assert result["footerVisible"], (source.name, result)
                    assert result["tableVisible"], (source.name, result)
                    assert result["inspectorAligned"], (source.name, result)
                    assert not errors, (source.name, errors)
                    print(f"OK {source.stem}: 1440x900, 7 rows, no overflow or page errors")
                    page.close()
            finally:
                browser.close()
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


if __name__ == "__main__":
    main()

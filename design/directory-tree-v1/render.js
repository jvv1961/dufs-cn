const path = require('path');
const { pathToFileURL } = require('url');
const { chromium } = require('../../output/ui-audit/node_modules/playwright');

const root = __dirname;
const source = pathToFileURL(path.join(root, 'index.html')).href;

(async () => {
  const browser = await chromium.launch({
    executablePath: 'C:/Program Files/Google/Chrome/Application/chrome.exe',
    headless: true,
  });
  try {
    const desktop = await browser.newPage({
      viewport: { width: 1440, height: 1000 },
      deviceScaleFactor: 1,
    });
    await desktop.goto(source, { waitUntil: 'load' });
    await desktop.screenshot({ path: path.join(root, 'desktop-sidebar.png') });
    console.log('desktop', await desktop.evaluate(() => ({
      viewport: innerWidth,
      documentWidth: document.documentElement.scrollWidth,
      sidebar: document.querySelector('.sidebar').getBoundingClientRect().width,
      actionCount: document.querySelectorAll('.file-row .action').length,
    })));
    await desktop.close();

    const mobile = await browser.newPage({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 1,
      isMobile: true,
      hasTouch: true,
    });
    await mobile.goto(source, { waitUntil: 'load' });
    await mobile.screenshot({ path: path.join(root, 'mobile-list.png') });
    console.log('mobile', await mobile.evaluate(() => ({
      viewport: innerWidth,
      documentWidth: document.documentElement.scrollWidth,
      directoryButton: getComputedStyle(document.querySelector('#openDrawer')).display,
      rowActionColumns: getComputedStyle(document.querySelector('.row-actions')).gridTemplateColumns,
    })));
    await mobile.close();

    const drawer = await browser.newPage({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 1,
      isMobile: true,
      hasTouch: true,
    });
    await drawer.goto(`${source}?drawer=open`, { waitUntil: 'load' });
    await drawer.waitForTimeout(300);
    await drawer.screenshot({ path: path.join(root, 'mobile-drawer.png') });
    console.log('drawer', await drawer.evaluate(() => ({
      viewport: innerWidth,
      documentWidth: document.documentElement.scrollWidth,
      open: document.body.classList.contains('drawer-open'),
      drawerWidth: document.querySelector('.drawer').getBoundingClientRect().width,
    })));
    await drawer.close();
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});

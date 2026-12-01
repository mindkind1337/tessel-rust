import assert from 'node:assert/strict'
import { dirname, join } from 'node:path'
import { readFile } from 'node:fs/promises'
import { createServer } from 'vite'
import vue from '@vitejs/plugin-vue'
import puppeteer from 'puppeteer-core'

// Run from the pinned Vue checkout with its dependencies installed.
const pdf = await readFile(process.env.TESSEL_PDF_FIXTURE)
const longPdf = await readFile(join(dirname(process.env.TESSEL_PDF_FIXTURE), 'long-pages.pdf'))
const fixtures = { 'mixed-widths.pdf': pdf.toString('base64'), 'long-pages.pdf': longPdf.toString('base64'),
  'damaged.pdf': Buffer.from('%PDF-1.7\ntruncated').toString('base64') }
for (const name of ['static-page', 'document-action', 'xfa-form']) {
  fixtures[name + '.pdf'] = (await readFile(join(dirname(process.env.TESSEL_PDF_FIXTURE), name + '.pdf'))).toString('base64')
}
const server = await createServer({
  configFile: false,
  cacheDir: '.vite-pdf-comparison',
  optimizeDeps: { exclude: ['pdfjs-dist', 'pdfjs-dist/build/pdf.worker.min.mjs'] },
  plugins: [vue(), {
    name: 'pdf-comparison',
    enforce: 'pre',
    configureServer(server) {
      server.middlewares.use('/pdf-check.html', (_req, res) => {
        res.setHeader('Content-Type', 'text/html')
        res.end('<style>body{margin:0}.pdf-pages-wrap{height:700px;overflow:auto}.pdf-page{display:block}</style><main id="app"></main><script type="module" src="/pdf-comparison.js"></script>')
      })
    },
    resolveId(id) {
      if (id === 'pdfjs-dist/build/pdf.worker.min.mjs?url') return '\0pdf-worker-url'
      if (id === '/pdf-comparison.js') return id
    },
    load(id) {
      if (id === '\0pdf-worker-url') return "export default '/node_modules/pdfjs-dist/build/pdf.worker.min.mjs'"
      if (id !== '/pdf-comparison.js') return
      return `import { createApp, h, ref } from 'vue'
        import View from '/src/renderer/src/components/PdfView.vue'
        const file = ref(new URLSearchParams(location.search).get('file') || 'mixed-widths.pdf')
        window.openFixture = name => { file.value = name }
        window.shellApi = { viewImage: async name => {
          const data = ${JSON.stringify(fixtures)}[name]
          return {ok:true,dataUrl:'data:application/pdf;base64,'+data}
        }}
        createApp({render: () => h(View,{file:file.value})}).mount('#app')`
    }
  }],
  server: { host: '127.0.0.1', port: 0 },
  logLevel: 'error'
})
let browser
try {
  await server.listen()
  browser = await puppeteer.launch({ executablePath: process.env.TESSEL_CHROMIUM, headless: true })
  const page = await browser.newPage()
  await page.setViewport({ width: 648, height: 850, deviceScaleFactor: 1 })
  page.on('pageerror', error => console.error(error.message))
  const url = `http://127.0.0.1:${server.httpServer.address().port}/pdf-check.html`
  let dialogs = 0
  page.on('dialog', async dialog => { dialogs++; await dialog.dismiss() })
  await page.goto(url + '?file=damaged.pdf')
  await page.waitForFunction(() => document.querySelector('.fview-note.error')?.textContent === 'This PDF could not be read.')
  await page.evaluate(() => window.openFixture('static-page.pdf'))
  let baseline
  for (const file of ['static-page', 'document-action', 'xfa-form']) {
    if (file !== 'static-page') await page.goto(url + '?file=' + file + '.pdf')
    await page.waitForFunction(() => {
      const canvas = document.querySelector('canvas.pdf-page')
      return canvas && canvas.getContext('2d').getImageData(20, 20, 1, 1).data[2] === 255
        && canvas.getContext('2d').getImageData(20, 20, 1, 1).data[0] === 0
    })
    const image = await page.$eval('canvas.pdf-page', canvas => canvas.toDataURL())
    if (file === 'static-page') baseline = image
    else assert.equal(image, baseline)
    assert.equal(await page.$$eval('.pdf-pages-wrap input, .pdf-pages-wrap textarea, .pdf-pages-wrap .error', nodes => nodes.length), 0)
  }
  assert.equal(dialogs, 0)
  console.log('Damaged PDF recovered, document action and XFA displayed only static page pixels.')
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/pdf-check.html`)
  for (const [width, scale] of [[648, 1], [948, 1.5], [348, 0.5]]) {
    await page.setViewport({ width, height: 850, deviceScaleFactor: 1 })
    await page.waitForFunction(scale => {
      const pages = [...document.querySelectorAll('.pdf-page')]
      return pages.length === 2 && pages.every((p, i) => {
        if (p.clientWidth !== [300, 600][i] * scale || p.width !== p.clientWidth) return false
        const [red, green, blue] = p.getContext('2d').getImageData(10, p.height - 10, 1, 1).data
        return blue > green && green > red
      })
    }, { timeout: 15000 }, scale)
    const state = await page.evaluate(() => ({
      count: document.querySelector('.pdf-pages').textContent,
      zoom: document.querySelector('.pdf-zoom').textContent,
      heights: [...document.querySelectorAll('.pdf-page')].map(p => p.clientHeight)
    }))
    assert.deepEqual(state, { count: '2 pages', zoom: `${scale*100} %`, heights: [180 * scale, 320 * scale] })
  }
  await page.setViewport({ width: 188, height: 850, deviceScaleFactor: 2 })
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/pdf-check.html?file=long-pages.pdf`)
  await page.waitForFunction(() => document.querySelectorAll('canvas').length === 32 && document.querySelector('.pdf-zoom').textContent === '100 %')
  const zoom = async (button, expected) => {
    await page.click('button[aria-label="' + button + '"]')
    await page.waitForFunction(expected => document.querySelector('.pdf-zoom').textContent === expected + ' %', {}, expected)
  }
  for (let percent = 125; percent <= 400; percent += 25) await zoom('Zoom in', percent)
  await zoom('Zoom in', 400)
  for (let percent = 375; percent >= 25; percent -= 25) await zoom('Zoom out', percent)
  await zoom('Zoom out', 25)
  await page.click('button.pdf-btn:last-child')
  await page.evaluate(() => {
    const pane = document.querySelector('.pdf-pages-wrap')
    pane.scrollTop = pane.scrollHeight
  })
  await page.waitForFunction(() => {
    const last = document.querySelector('canvas[data-page="32"]')
    return last && last.clientWidth === 140 && last.width === 280 && last.getContext('2d').getImageData(5, 5, 1, 1).data[0] > 200
  })
  const replacementError = new Promise(resolve => page.once('pageerror', e => resolve(e.message)))
  await page.evaluate(() => {
    document.querySelector('button[aria-label="Zoom in"]').click()
    window.openFixture('mixed-widths.pdf')
  })
  const replacement = await Promise.race([replacementError, page.waitForFunction(() => {
    const pages = document.querySelectorAll('canvas')
    if (pages.length !== 2) return false
    const last = pages[1]
    const pixel = last.getContext('2d').getImageData(8, last.height - 8, 1, 1).data
    return last.width === 1500 && pixel[2] > pixel[0]
  }, {timeout: 15000}).then(() => 'replaced')])
  if (process.env.TESSEL_EXPECT_PDF_REPLACEMENT) assert.equal(replacement, 'replaced')
  else if (replacement !== 'replaced') assert.match(replacement, /pdf\.destroy is not a function/)
  console.log('Vue PDF fit, zoom limits, scrolling and 2x pixels passed. Replacement:', replacement)
} finally {
  try { await browser?.close() } finally { await server.close() }
}

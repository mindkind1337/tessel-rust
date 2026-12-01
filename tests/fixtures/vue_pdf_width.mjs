import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { createServer } from 'vite'
import vue from '@vitejs/plugin-vue'
import puppeteer from 'puppeteer-core'

// Run from the pinned Vue checkout with its dependencies installed.
const pdf = await readFile(process.env.TESSEL_PDF_FIXTURE)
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
      return `import { createApp } from 'vue'
        import View from '/src/renderer/src/components/PdfView.vue'
        window.shellApi = { viewImage: async () => ({ok:true,dataUrl:'data:application/pdf;base64,${pdf.toString('base64')}'}) }
        createApp(View,{file:'mixed-widths.pdf'}).mount('#app')`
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
  console.log('Vue PDF page count and rendered dimensions passed at 648, 948 and 348 pixels.')
} finally {
  try { await browser?.close() } finally { await server.close() }
}

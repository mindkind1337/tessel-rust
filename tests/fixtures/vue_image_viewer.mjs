import assert from 'node:assert/strict'
import { createServer } from 'vite'
import vue from '@vitejs/plugin-vue'
import puppeteer from 'puppeteer-core'

// Run in the pinned Vue checkout with its installed dependencies.
const html = `<main id="app"></main><script type="module">
import { createApp, h, ref } from 'vue'
import ImageViewer from '/src/renderer/src/components/ImageViewer.vue'
import '/src/renderer/src/style.css'
const canvas = document.createElement('canvas')
canvas.width = 100
canvas.height = 2000
const src = canvas.toDataURL()
window.opened = []
window.shellApi = { openImageExternally: file => window.opened.push(file) }
const visible = ref(true)
createApp({render: () => visible.value
  ? h(ImageViewer,{src,title:'Portrait',file:location.search ? null : 'portrait.png',onClose:() => visible.value=false})
  : h('button',{id:'document',onClick:()=>visible.value=true},'Portrait')
}).mount('#app')
</script>`
const server = await createServer({ configFile:false, plugins:[vue(), {
  name:'image-viewer-fixture',
  configureServer(server) {
    server.middlewares.use('/viewer.html', async (_,res,next) => {
      try {
        res.setHeader('Content-Type','text/html')
        res.end(await server.transformIndexHtml('/viewer.html',html))
      } catch (err) { next(err) }
    })
  }
}],server:{host:'127.0.0.1',port:0},logLevel:'error' })
let browser
try {
  await server.listen()
  browser = await puppeteer.launch({ executablePath: process.env.TESSEL_CHROMIUM, headless:true })
  const page = await browser.newPage()
  const url = `http://127.0.0.1:${server.httpServer.address().port}/viewer.html`
  await page.setViewport({width:900,height:720})
  await page.goto(url)
  await page.waitForFunction(() => document.querySelector('.imgview-size')?.textContent === '100 × 2000')
  const bounds = () => page.$eval('.imgview-img', img => [img.clientWidth,img.clientHeight])
  const [w,h] = await bounds()
  assert(h > 0 && h < 720 && Math.abs(w - h/20) < 1)
  await page.click('.imgview-img')
  assert.deepEqual(await bounds(), [100,2000])
  await page.$eval('.imgview-stage', el => {el.scrollTop=650})
  assert.equal(await page.$eval('.imgview-stage', el=>el.scrollTop),650)
  await page.click('.imgview-bar button')
  assert.deepEqual(await page.evaluate(()=>window.opened), ['portrait.png'])
  await page.keyboard.press('Escape')
  await page.waitForSelector('#document')
  await page.click('#document')
  assert.deepEqual(await bounds(), [w,h])
  await page.goto(url+'?memory')
  await page.waitForSelector('.imgview-close')
  assert.equal(await page.$$eval('.imgview-bar button', all=>all.length),1)
  console.log(`Vue image viewer: fit ${w} × ${h}, original 100 × 2000, scroll, Escape, reopen and external handoff passed.`)
} finally { try { await browser?.close() } finally { await server.close() } }

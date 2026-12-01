import assert from 'node:assert/strict'
import {createServer} from 'vite'
import vue from '@vitejs/plugin-vue'
import puppeteer from 'puppeteer-core'

const html = `<main id="app"></main><script type="module">
import {createApp,h,ref} from 'vue'
import RichView from '/src/renderer/src/components/RichView.vue'
const text = ref('é'.repeat(307201))
window.change = source => text.value = source
window.sourceClicks = 0
window.images = []
window.shellApi = {viewImage: async path => {
  window.images.push(path)
  return {ok:true,dataUrl:'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=='}
}}
createApp({render:()=>h(RichView,{kind:'markdown',file:'C:/fixture/guide.md',text:text.value,onOpen:path=>window.opened=path,onSource:()=>window.sourceClicks++})}).mount('#app')
</script>`
const server=await createServer({configFile:false,plugins:[vue(),{
  name:'markdown-gate-fixture',configureServer(server){
    server.middlewares.use('/markdown.html',async (_,res,next)=>{
      try {res.setHeader('Content-Type','text/html; charset=utf-8');res.end(await server.transformIndexHtml('/markdown.html',html))}
      catch(e){next(e)}
    })
  }
}],server:{host:'127.0.0.1',port:0},logLevel:'error'})
let browser
try {
  await server.listen()
  browser=await puppeteer.launch({executablePath:process.env.TESSEL_CHROMIUM,headless:true})
  const page=await browser.newPage()
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/markdown.html`)
  const gate = '[data-test="markdown-size-gate"]'
  const source = '[data-test="markdown-show-source"]'
  const render = '[data-test="markdown-render-anyway"]'
  await page.waitForSelector(gate + '[data-state="gate"]')
  await page.click(source)
  assert.equal(await page.evaluate(()=>window.sourceClicks), 1)
  await page.click(render)
  await page.waitForFunction(()=>!document.querySelector('[data-test="markdown-size-gate"]'))
  await page.evaluate(()=>window.change('é'.repeat(524289)))
  await page.waitForSelector(gate + '[data-state="too-large"]')
  assert.equal(await page.$(render), null)
  await page.click(source)
  assert.equal(await page.evaluate(()=>window.sourceClicks), 2)
  await page.evaluate(()=>window.change([
    '# Guide', '[Read notes](notes.md)', '![Local](pixel.gif)',
    '<input value="private">', '```mermaid', 'flowchart LR', ' A --> B', '```'
  ].join('\n\n')))
  await page.waitForFunction(()=>document.querySelector('article img')?.naturalWidth === 1)
  await page.waitForSelector('article .md-mermaid svg', {timeout:60000})
  assert.equal(await page.$('article input'), null)
  assert.deepEqual(await page.evaluate(()=>window.images.map(p=>p.replaceAll(String.fromCharCode(92),'/'))), ['C:/fixture/pixel.gif'])
  await page.click('article a[href="notes.md"]')
  assert.equal(await page.evaluate(()=>window.opened.replaceAll(String.fromCharCode(92),'/')), 'C:/fixture/notes.md')
  console.log('Vue Markdown size gates, source actions, image, link, sanitized markup and Mermaid passed.')
} finally {try{await browser?.close()}finally{await server.close()}}

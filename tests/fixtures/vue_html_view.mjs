import assert from 'node:assert/strict'
import { createServer } from 'vite'
import vue from '@vitejs/plugin-vue'
import puppeteer from 'puppeteer-core'

// Mount the reference component with a local preview endpoint and a synthetic draft.
const draft = '<h1>Title</h1><p>First &amp; second</p><p>Last<br>line</p><script>document.body.dataset.ran="yes"</script>'
const app = `<main id="app"></main><script type="module">
import {createApp,h,ref} from 'vue'
import HtmlView from '/src/renderer/src/components/HtmlView.vue'
import {setLinkRouter} from '/src/renderer/src/links/openTarget.js'
const plain = ref(true)
window.setPlain = value => plain.value = value
window.shellApi = {previewUrl:async () => ({ok:true,url:location.origin+'/sample/index.html'})}
setLinkRouter({open:(url,options) => window.opened={url,options}})
createApp({render:() => h(HtmlView,{file:'/sample/index.html',root:'/sample',plain:plain.value,text:${JSON.stringify(draft).replaceAll('<', '\\u003c')}})}).mount('#app')
</script>`
const server = await createServer({configFile:false,plugins:[vue(),{
  name:'html-view-check',
  configureServer(server) {
    server.middlewares.use(async (req,res,next)=>{
      const path = req.url.split('?')[0]
      if (!['/host.html','/sample/index.html','/sample/next.html'].includes(path)) return next()
      try {
        res.setHeader('Content-Type','text/html; charset=utf-8')
        res.end(path==='/host.html' ? await server.transformIndexHtml(path,app)
          : path==='/sample/index.html' ? draft+'<a href="next.html">Next</a>' : '<p>Second page</p>')
      } catch(e) { next(e) }
    })
  }
}],server:{host:'127.0.0.1',port:0},logLevel:'error'})
let browser
try {
  await server.listen()
  browser=await puppeteer.launch({executablePath:process.env.TESSEL_CHROMIUM,headless:true})
  const page=await browser.newPage()
  const origin=`http://127.0.0.1:${server.httpServer.address().port}`
  await page.goto(origin+'/host.html')
  const select=name=>'[data-test="html-'+name+'"]'
  await page.waitForSelector(select('plain'))
  assert.equal(await page.$eval(select('plain'),node=>node.textContent),'Title\nFirst & second\nLast\nline')
  await page.evaluate(()=>window.setPlain(false))
  const frameBody=fn=>page.waitForFunction(fn)
  await frameBody(()=>document.querySelector('iframe')?.contentDocument?.querySelector('a'))
  assert.equal(await page.$eval('iframe',el=>el.contentDocument.body.dataset.ran),undefined)
  await page.click(select('trust-no'))
  await page.click(select('scripts'))
  await page.click(select('trust-yes'))
  await frameBody(()=>document.querySelector('iframe')?.contentDocument?.body?.dataset.ran==='yes')
  const frame=await (await page.$('iframe')).contentFrame()
  await frame.click('a')
  await frameBody(()=>document.querySelector('iframe')?.contentDocument?.body?.textContent==='Second page')
  await page.click(select('reload'))
  await frameBody(()=>document.querySelector('iframe')?.contentDocument?.querySelector('a'))
  await page.click(select('open-browser'))
  assert.deepEqual(await page.evaluate(()=>window.opened),{url:origin+'/sample/index.html',options:{builtin:true}})
  await page.click(select('scripts'))
  await frameBody(()=>{const f=document.querySelector('iframe');return f?.sandbox.value==='allow-same-origin' && f.contentDocument?.querySelector('a') && !f.contentDocument.body.dataset.ran})
  console.log('Vue HTML plain text, restricted preview, trust, link, reload, browser handoff and revocation passed.')
} finally {try {await browser?.close()} finally {await server.close()}}

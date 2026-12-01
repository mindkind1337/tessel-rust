import assert from 'node:assert/strict'
import {createServer} from 'vite'
import vue from '@vitejs/plugin-vue'
import puppeteer from 'puppeteer-core'

const html = `<main id="app"></main><script type="module">
import {createApp,h} from 'vue'
import Attachments from '/src/renderer/src/components/chat/orca/NativeChatImageAttachments.vue'
const url='data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=='
window.shellApi = {chat:{imageSaveAs: async ({dataUrl}) => {
  window.savedOriginal = dataUrl === url
  return {ok:true}
}}}
const blocks=['First','Second'].map(alt=>({type:'image-ref',url,alt,source:'pasted'}))
createApp({render:()=>h(Attachments,{blocks})}).mount('#app')
</script>`
const server=await createServer({configFile:false,plugins:[vue(),{
  name:'chat-gallery-fixture',configureServer(server){
    server.middlewares.use('/gallery.html',async (_,res,next)=>{
      try {res.setHeader('Content-Type','text/html; charset=utf-8');res.end(await server.transformIndexHtml('/gallery.html',html))}
      catch(e){next(e)}
    })
  }
}],server:{host:'127.0.0.1',port:0},logLevel:'error'})
let browser
try {
  await server.listen()
  browser=await puppeteer.launch({executablePath:process.env.TESSEL_CHROMIUM,headless:true})
  const page=await browser.newPage()
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/gallery.html`)
  const selector = id => '[data-test="'+id+'"]'
  await page.waitForSelector(selector('nc-image-thumb'))
  assert.equal((await page.$$(selector('nc-image-thumb'))).length,2)
  await page.click(selector('nc-image-thumb'))
  await page.waitForFunction(()=>document.querySelector('.nc-lightbox-img')?.naturalWidth===1)
  assert.equal(await page.$eval('.nc-lightbox-count',el=>el.textContent.trim()),'1 of 2')
  await page.click(selector('chat-image-lightbox-next'))
  assert.equal(await page.$eval('.nc-lightbox-count',el=>el.textContent.trim()),'2 of 2')
  await page.keyboard.press('ArrowRight')
  assert.equal(await page.$eval('.nc-lightbox-count',el=>el.textContent.trim()),'1 of 2')
  await page.click(selector('chat-image-lightbox-save'))
  await page.waitForFunction(()=>window.savedOriginal===true)
  await page.keyboard.press('Escape')
  await page.waitForSelector(selector('chat-image-lightbox'),{hidden:true})
  console.log('Vue chat gallery: two memory thumbnails, source pixels, next, keyboard wrap and Escape passed.')
} finally {try{await browser?.close()}finally{await server.close()}}

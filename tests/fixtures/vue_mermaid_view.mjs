import assert from 'node:assert/strict'
import {createServer} from 'vite'
import vue from '@vitejs/plugin-vue'
import puppeteer from 'puppeteer-core'

const html = `<main id="app"></main><script type="module">
import {createApp,h,ref} from 'vue'
import RichView from '/src/renderer/src/components/RichView.vue'
const text=ref('flowchart LR\\n  Entrée[Entrée] --> Sortie[Sortie]')
document.body.style.backgroundColor = location.search === '?dark' ? '#14161b' : 'white'
window.change = source => text.value = source
createApp({render:()=>h(RichView,{kind:'mermaid',file:'diagram.mmd',text:text.value})}).mount('#app')
</script>`
const server=await createServer({configFile:false,plugins:[vue(),{
  name:'mermaid-fixture',configureServer(server){
    server.middlewares.use('/diagram.html',async (_,res,next)=>{
      try {res.setHeader('Content-Type','text/html; charset=utf-8');res.end(await server.transformIndexHtml('/diagram.html',html))}
      catch(e){next(e)}
    })
  }
}],server:{host:'127.0.0.1',port:0},logLevel:'error'})
let browser
try {
  await server.listen()
  browser=await puppeteer.launch({executablePath:process.env.TESSEL_CHROMIUM,headless:true})
  const page=await browser.newPage()
  const colors=[]
  for(const theme of ['light','dark']){
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/diagram.html?${theme}`)
    await page.waitForSelector('.fview-mermaid .node rect',{timeout:60000})
    const state=await page.evaluate(()=>({
      labels:[...document.querySelectorAll('.fview-mermaid .node')].map(el=>el.textContent.trim()),
      fill:getComputedStyle(document.querySelector('.node rect')).fill
    }))
    assert.deepEqual(state.labels,['Entrée','Sortie'])
    colors.push(state.fill)
    await page.evaluate(()=>window.change('flowchart LR\n  A -->'))
    await page.waitForFunction(()=>document.querySelector('.fview-mermaid .error')?.textContent.includes('Diagram error:'))
    assert.equal(await page.$('.fview-mermaid svg'),null)
  }
  assert.notEqual(colors[0], colors[1])
  console.log('Vue Mermaid labels, light/dark node fills and invalid-edge error passed.',colors)
} finally {try{await browser?.close()}finally{await server.close()}}

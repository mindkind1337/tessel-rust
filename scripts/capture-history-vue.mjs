// Render the pinned Vue component with synthetic data in an isolated Electron profile.
// Usage: node scripts/capture-history-vue.mjs REFERENCE_ROOT ELECTRON_EXE OUTPUT_DIRECTORY
import fs from 'node:fs/promises';
import path from 'node:path';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { spawn } from 'node:child_process';
const [reference, electron, output] = process.argv.slice(2).map(p => path.resolve(p));
const require = createRequire(path.join(reference, 'package.json'));
const { createServer } = await import(pathToFileURL(require.resolve('vite')));
const { default: vue } = await import(pathToFileURL(require.resolve('@vitejs/plugin-vue')));
await fs.mkdir(output, { recursive: true });
const run = await fs.mkdtemp(path.join(output, 'history-vue-'));
const source = path.join(reference, 'src/renderer/src').replaceAll('\\', '/');
const fixture = JSON.parse(await fs.readFile(new URL('../tests/fixtures/history_visual.json', import.meta.url)));
await fs.writeFile(path.join(run, 'index.html'), '<html><body><div id="app"></div><script type="module" src="/main.js"></script></body></html>');
await fs.writeFile(path.join(run, 'main.js'), `
import {createApp,h} from 'vue';
import History from '/@fs/${source}/components/ScmHistoryPanel.vue';
import {setUiLanguage} from '/@fs/${source}/i18n/index.js';
await setUiLanguage('fr');
import '/@fs/${source}/style.css';
import '/@fs/${source}/sourceControl.css';
window.shellApi={scm:{history:async()=>(${JSON.stringify(fixture)}),commitFiles:async()=>({ok:true,entries:[]})}};
document.body.style.cssText='margin:0;width:330px;height:800px';
createApp({render:()=>h('div',{style:'width:330px;height:800px;display:flex;flex-direction:column;background:var(--surface)'},[h(History,{root:'/synthetic/history',base:'origin/stable'})])}).mount('#app');
`);
const server = await createServer({configFile:false,root:run,plugins:[vue()],resolve:{alias:{vue:require.resolve('vue/dist/vue.esm-bundler.js')}},server:{host:'127.0.0.1',port:0,watch:null,fs:{allow:[reference,run]}},logLevel:'warn'});
await server.listen();
const url = server.resolvedUrls.local[0];
const main = path.join(run, 'main.cjs');
await fs.writeFile(main, `
const {app,BrowserWindow}=require('electron'); const fs=require('fs');
app.setPath('userData',${JSON.stringify(path.join(run,'profile'))});
app.whenReady().then(async()=>{
const w=new BrowserWindow({show:false,width:330,height:800,useContentSize:true,webPreferences:{contextIsolation:true,nodeIntegration:false,sandbox:true}});
w.webContents.session.webRequest.onBeforeRequest((d,cb)=>cb({cancel:!d.url.startsWith(${JSON.stringify(url)})&&!d.url.startsWith('data:')}));
try {
await w.loadURL(${JSON.stringify(url)});
await new Promise(r=>setTimeout(r,1500));
await w.webContents.executeJavaScript('document.querySelector("[data-test=sc-history-toggle]").click()');
await new Promise(r=>setTimeout(r,500));
const report=await w.webContents.executeJavaScript('JSON.stringify({rows:document.querySelectorAll("[data-test=git-history-row]").length,refs:[...document.querySelectorAll(".sch-ref")].map(x=>({text:x.textContent,title:x.title,width:x.getBoundingClientRect().width})),more:[...document.querySelectorAll(".sch-more")].map(x=>({text:x.textContent,title:x.title}))})');
fs.writeFileSync(${JSON.stringify(path.join(run,'report.json'))},report);
if(JSON.parse(report).rows!==3)throw Error('Fixture did not render three commits');
fs.writeFileSync(${JSON.stringify(path.join(run,'vue.png'))},(await w.webContents.capturePage()).toPNG());
w.destroy();app.exit(0);
}catch(e){console.error(e);app.exit(1)}
});
setTimeout(()=>app.exit(2),25000);
`);
try {
 const env={...process.env};
 delete env.ELECTRON_RUN_AS_NODE;
 const child=spawn(electron,[main],{windowsHide:true,stdio:'inherit',env});
 const code=await new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',resolve)});
 if(code!==0)throw Error(`Reference capture failed (${code}); see ${run}`);
 console.log(path.join(run,'vue.png'));
} finally { await server.close(); }

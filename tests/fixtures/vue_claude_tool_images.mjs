import assert from 'node:assert/strict'
import {registerHooks} from 'node:module'
import {resolve} from 'node:path'
import {pathToFileURL} from 'node:url'

// The Vue build loads JSON through Vite. Give Node the same import type.
registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('.') && !/\.[a-z]+$/i.test(specifier) ? specifier+'.js' : specifier,context)
  },
  load(url, context, next) {
    return next(url, url.endsWith('.json') ? {...context, importAttributes: {type: 'json'}} : context)
  }
})
const reference = process.argv[2]
if (!reference) throw new Error('Expected the Vue reference checkout as the first argument')
const moduleUrl = pathToFileURL(resolve(reference, 'src/main/chat/claudeFrames.js'))
const {toolResultImages} = await import(moduleUrl)
const data = 'R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=='
const native = {type: 'image', source: {type: 'base64', media_type: 'image/gif', data}}
const duplicate = {type: 'image', mimeType: 'image/png', data}
const remote = {type: 'image', source: {type: 'url', url: 'https://example.invalid/never-fetched'}}
const result = toolResultImages([native, duplicate, remote])
assert.equal(result.images.length, 1)
assert.equal(result.images[0].name, 'image.gif')
assert.equal(result.images[0].dataUrl, 'data:image/gif;base64,' + data)
assert.equal(result.imagesMore, 1)
console.log('Claude tool result: original GIF, duplicate removed, one unsupported image counted.')

const {claudeHistoryEvents, HISTORY_LIMITS} = await import(new URL('transcriptHistory.js', moduleUrl))
const {resolveHistoryAttachments, ATTACHMENT_LIMITS} = await import(new URL('historyAttachments.js',moduleUrl))
const lines = [
  {type:'user',uuid:'first',message:{content:[{type:'text',text:'first image'},native]}},
  {type:'assistant',message:{id:'answer',content:[{type:'text',text:'part one'}]}},
  {type:'assistant',message:{id:'answer',content:[{type:'text',text:'part two'}]}},
  {type:'assistant',message:{id:'read',content:[{type:'tool_use',id:'read',name:'Read',input:{}}]}},
  {type:'user',message:{content:[{type:'tool_result',tool_use_id:'read',content:'tool caption'}]},toolUseResult:{type:'image',file:{type:'image/gif',base64:data}}},
  {type:'user',isMeta:true,message:{content:'hidden metadata'}},
  {type:'assistant',isSidechain:true,message:{content:'hidden sidechain'}}
].map(line=>JSON.stringify(line))
const history = resolveHistoryAttachments(claudeHistoryEvents(lines,{...HISTORY_LIMITS,attachments:ATTACHMENT_LIMITS}))
assert.equal(history.filter(e=>e.images?.[0]?.dataUrl==='data:image/gif;base64,'+data).length,2)
assert.ok(JSON.stringify(history).includes('part one\\n\\npart two'))
assert.ok(!JSON.stringify(history).includes('hidden'))
console.log('Claude history: original user and tool images, joined reply and hidden records verified.')

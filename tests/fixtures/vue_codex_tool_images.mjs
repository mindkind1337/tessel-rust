import assert from 'node:assert/strict'
import {registerHooks} from 'node:module'
import {resolve} from 'node:path'
import {pathToFileURL} from 'node:url'

// Match Vite's extension lookup and JSON imports when running the reference in Node.
registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith('.') && !/\.[a-z]+$/i.test(specifier)) return next(specifier + '.js', context)
    return next(specifier, context)
  },
  load(url, context, next) {
    return next(url, url.endsWith('.json') ? {...context, importAttributes: {type:'json'}} : context)
  }
})
assert.ok(process.argv[2], 'Expected the Vue reference checkout')
const reference = pathToFileURL(resolve(process.argv[2], 'src/main/chat/codexChat.js'))
const {createCodexState, normalizeCodexNotification} = await import(reference)
const state = createCodexState({threadId:'thread'})
const data = 'R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw=='
for (const [item, caption, name] of [
  [{type:'mcpToolCall', result:{content:[{type:'image', data, mimeType:'image/gif'}, {type:'text',text:'tool caption'}]}}, 'tool caption', 'image.gif'],
  [{type:'dynamicToolCall', contentItems:[{type:'inputText',text:'dynamic caption'}, {type:'inputImage',imageUrl:'data:image/gif;base64,'+data}]}, 'dynamic caption', 'image.gif'],
  [{type:'imageGeneration', result:data, revisedPrompt:'generated caption', savedPath:'saved/landscape.gif'}, 'generated caption', 'landscape.gif']
]) {
  const events = normalizeCodexNotification('item/completed', {threadId:'thread',item:{...item,id:item.type}},state)
  const result = events.find(e=>e.type==='toolResult')
  assert.equal(result.text, caption)
  assert.equal(result.images[0].name, name)
  assert.equal(result.images[0].dataUrl, 'data:image/gif;base64,'+data)
}
console.log('Vue Codex reference: three original images, captions and names verified.')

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

const {mkdtemp, writeFile, rm} = await import('node:fs/promises')
const {tmpdir} = await import('node:os')
const {imageFromUrl, noteAttachments, resolveHistoryAttachments, localPath} =
  await import(new URL('historyAttachments.js', reference))
const dir = await mkdtemp(resolve(tmpdir(), 'tessel-gallery-reference-'))
try {
  const file = resolve(dir, 'my picture.gif')
  await writeFile(file, Buffer.from(data, 'base64'))
  const fileUrl = pathToFileURL(file).href
  const event = noteAttachments({type:'user', text:''}, [imageFromUrl(fileUrl)])
  resolveHistoryAttachments([event])
  assert.equal(event.images[0].dataUrl, 'data:image/gif;base64,'+data)
  assert.equal(event.images[0].name, 'my picture.gif')
  assert.equal(localPath('//example.invalid/share/photo.gif'),null)
  const remote = noteAttachments({type:'user',text:''},[imageFromUrl(fileUrl)])
  resolveHistoryAttachments([remote], undefined, {local:false})
  assert.equal(remote.images[0].remote,true)
  assert.equal(remote.images[0].dataUrl,undefined)
  console.log('Vue reference: local bytes and file URL verified; host path stays remote.')
} finally {
  await rm(dir,{recursive:true,force:true})
}


// Vue supplies the worktree of this conversation when resolving relative image paths.
const {localImageTarget} = await import(new URL('../../renderer/src/components/chat/orca/native-chat-local-image-src.js', reference))
const ctx = {worktreePath: '/workspace/conversation'}
for (const name of ['./images/my picture.gif', 'images\\my picture.gif', '#orca-native-chat-file=images%2Fmy%20picture.gif']) {
  assert.equal(localImageTarget(name, ctx), '/workspace/conversation/images/my picture.gif')
}
for (const name of ['../outside.png', 'ssh://host/path.png', 'https://example.invalid/x.png', '#fragment.gif']) {
  assert.equal(localImageTarget(name, ctx), null)
}
assert.equal(localImageTarget('images/shot.png', ctx, {localFiles:false}), null)
console.log('Vue conversation folder, encoded image link and excluded sources verified.')

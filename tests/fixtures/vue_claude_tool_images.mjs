import assert from 'node:assert/strict'
import {registerHooks} from 'node:module'
import {resolve} from 'node:path'
import {pathToFileURL} from 'node:url'

// The Vue build loads JSON through Vite. Give Node the same import type.
registerHooks({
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

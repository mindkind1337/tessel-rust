import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { mount } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import DocView from '../components/DocView.vue'

vi.mock('../office/bytes', () => ({
  loadBytes: async (file) => ({ bytes: new Uint8Array(readFileSync(join(process.env.TESSEL_SLIDE_FIXTURES, file))) })
}))

it.each(['pptx', 'odp'])('shows ordered slides, blank pages and an empty %s deck', async (ext) => {
  const view = mount(DocView, { props: { file: 'ordered.' + ext, kind: 'slides' } })
  try {
    await vi.waitFor(() => expect(view.findAll('.doc-slide')).toHaveLength(3))
    const slides = view.findAll('.doc-slide')
    expect(slides.map(slide => slide.get('.doc-slide-num').text())).toEqual(['Slide 1', 'Slide 2', 'Slide 3'])
    expect(slides.map(slide => slide.findAll('.doc-p').map(p => p.text()))).toEqual([['First'], [], ['Last']])
    await view.setProps({ file: 'empty.' + ext })
    await vi.waitFor(() => expect(view.text()).toContain('This presentation has no slide.'))
    expect(view.findAll('.doc-slide')).toHaveLength(0)
  } finally {
    view.unmount()
  }
})

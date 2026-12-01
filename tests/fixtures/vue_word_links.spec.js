import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { mount } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import DocView from '../components/DocView.vue'

const { openTarget } = vi.hoisted(() => ({ openTarget: vi.fn() }))
vi.mock('../links/openTarget', () => ({ openTarget }))
vi.mock('../office/bytes', () => ({
  loadBytes: async file => ({ bytes: new Uint8Array(readFileSync(join(process.env.TESSEL_DOCX_FIXTURES, file))) })
}))

it('keeps Word hyperlink runs clickable and leaves unresolved or local destinations as text', async () => {
  const view = mount(DocView, { props: { file: 'links.docx', kind: 'doc' } })
  try {
    await vi.waitFor(() => expect(view.findAll('a')).toHaveLength(2))
    expect(view.get('article').element.textContent).toContain('Tessel Docs — Local / Missing')
    expect(view.get('article').element.textContent).toContain('A‑B\nC')
    for (const anchor of view.findAll('a')) {
      await anchor.trigger('click')
      expect(openTarget).toHaveBeenLastCalledWith('https://example.org/manual?a=1&b=2', { event: expect.anything() })
    }
  } finally {
    view.unmount()
  }
})

it('renders Word character styles, list levels, heading and table cells', async () => {
  const view = mount(DocView, { props: { file: 'formatted.docx', kind: 'doc' } })
  try {
    await vi.waitFor(() => expect(view.get('h2').text()).toBe('Title'))
    const spans = view.findAll('p')[0].findAll('span')
    expect(spans.map(span => [span.text(), span.classes()])).toEqual([
      ['Bold', ['doc-b']], ['Italic', ['doc-i']], ['Underlined', ['doc-u']],
      ['Both', ['doc-b', 'doc-i']], ['Plain', []]
    ])
    expect(view.findAll('.doc-li').map(item => [item.text(), item.element.style.marginLeft]))
      .toEqual([['Outer', '20px'], ['Inner', '40px']])
    expect(view.findAll('td').map(cell => cell.text())).toEqual(['Left', 'Right'])
  } finally {
    view.unmount()
  }
})

import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { mount } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import DocView from '../components/DocView.vue'

const { openTarget } = vi.hoisted(() => ({ openTarget: vi.fn() }))
vi.mock('../links/openTarget', () => ({ openTarget }))

vi.mock('../office/bytes', () => ({
  loadBytes: async (file) => ({ bytes: new Uint8Array(readFileSync(join(process.env.TESSEL_ODT_FIXTURES, file))) })
}))

it('renders ODT body text, list, table, link and empty document', async () => {
  const view = mount(DocView, { props: { file: 'structured.odt', kind: 'doc' } })
  try {
    await vi.waitFor(() => expect(view.get('h2').text()).toBe('Heading'))
    expect(view.get('article').element.textContent).toContain('A' + ' '.repeat(100) + 'BC')
    expect(view.text()).not.toMatch(/Footnote|Comment/)
    expect(view.get('.doc-li').text()).toBe('Item')
    expect(view.findAll('td').map(td => td.text())).toEqual(['Left', 'Right'])
    expect(view.get('a').attributes('href')).toBe('https://example.org/')
    await view.get('a').trigger('click')
    expect(openTarget).toHaveBeenCalledWith('https://example.org/', { event: expect.anything() })
    await view.setProps({ file: 'empty.odt' })
    await vi.waitFor(() => expect(view.text()).toContain('This document has no text.'))
  } finally {
    view.unmount()
  }
})

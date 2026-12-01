import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { mount } from '@vue/test-utils'
import { expect, it, vi } from 'vitest'
import SheetView from '../components/SheetView.vue'

vi.mock('../office/bytes', () => ({
  loadBytes: async file => ({ bytes: new Uint8Array(readFileSync(join(process.env.TESSEL_WORKBOOK_FIXTURES, file))) })
}))

it.each(['rows.xlsx', 'rows.ods'])('opens %s, caps its rows, and switches sheets', async file => {
  const view = mount(SheetView, { props: { file } })
  try {
    await vi.waitFor(() => expect(view.findAll('[role="tab"]')).toHaveLength(2), { timeout: 20000 })
    const tabs = view.findAll('[role="tab"]')
    expect(tabs.map(tab => tab.text())).toEqual(['Data', 'Blank'])
    expect(view.get('.sheet-readonly').text()).toBe('Read-only')
    expect(view.findAll('thead th').map(cell => cell.text())).toEqual(['', 'A', 'B'])
    const rows = view.element.querySelectorAll('tbody tr')
    expect(rows).toHaveLength(5000)
    expect(Array.from(rows[4999].cells, cell => cell.textContent)).toEqual(['5000', '42', '42'])
    expect(view.get('.fview-note').text()).toBe('Only the first 5000 rows are shown (3 more).')
    await tabs[1].trigger('click')
    expect(view.get('.fview-note').text()).toBe('This sheet is empty.')
    await tabs[0].trigger('click')
    expect(view.element.querySelectorAll('tbody tr')).toHaveLength(5000)
  } finally {
    view.unmount()
  }
}, 30000)

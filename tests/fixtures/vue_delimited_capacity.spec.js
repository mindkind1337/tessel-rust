import { expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import RichView from '../components/RichView.vue'

it.each([['csv', ','], ['tsv', '\t']])('renders a header and 5000 data records for %s', (ext, delim) => {
  const text = ['Name' + delim + 'Value', ...Array.from({ length: 5003 }, (_, i) => 'entry' + delim + (i + 1))].join('\n')
  const view = mount(RichView, { props: { file: 'records.' + ext, kind: 'table', text } })
  try {
    expect(view.findAll('th').map(cell => cell.text())).toEqual(['#', 'Name', 'Value'])
    const rows = view.findAll('tbody tr')
    expect(rows).toHaveLength(5000)
    expect(rows[4999].findAll('td').map(cell => cell.text())).toEqual(['5000', 'entry', '5000'])
    expect(view.get('.fview-note').text()).toContain('3 more rows')
  } finally {
    view.unmount()
  }
})

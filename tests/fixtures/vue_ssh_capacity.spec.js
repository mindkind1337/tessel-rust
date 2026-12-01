import { it, expect } from 'vitest'
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createRemoteHosts } from '../remoteHosts'

it('retains separate ids for the same endpoint and stops adding at 500', () => {
  const dir = mkdtempSync(join(tmpdir(), 'tessel-ssh-capacity-'))
  try {
    const targets = Array.from({ length: 499 }, (_, n) => ({ id: String(n), host: 'server' }))
    writeFileSync(join(dir, 'remote-hosts.json'), JSON.stringify({ version: 1, targets }))
    const hosts = createRemoteHosts({ dir, home: dir })
    expect(hosts.list()).toHaveLength(499)
    const last = hosts.add({ host: 'server' })
    expect(last.ok).toBe(true)
    expect(hosts.add({ host: 'server' })).toMatchObject({ ok: false, error: 'too-many' })
    expect(hosts.update(last.target.id, { label: 'Copy' }).ok).toBe(true)
    const saved = createRemoteHosts({ dir, home: dir }).list()
    expect(saved).toHaveLength(500)
    expect(new Set(saved.map(row => row.id)).size).toBe(500)
    expect(saved[499].label).toBe('Copy')
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

// SPDX-License-Identifier: Apache-2.0
import {createHash} from 'node:crypto'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parse} from './csv.mjs'

export const root = fileURLToPath(new URL('../inputs/',import.meta.url))
export const digest = bytes => createHash('sha256').update(bytes).digest('hex')
export function inputs(dir = root) {
  const manifest = JSON.parse(readFileSync(join(dir,'index.json'),'utf8'))
  if (manifest.version !== 1 || !manifest.files?.length) throw Error('Invalid manifest')
  const ids = new Set()
  return manifest.files.map(file => {
    if (!/^[a-z0-9-]+$/.test(file.key) || ids.has(file.key)) throw Error('Invalid source key')
    ids.add(file.key)
    const bytes = readFileSync(join(dir,file.key+'.csv'))
    if (digest(bytes)!==file.sha256) throw Error('Changed input '+file.key)
    const decoded = new TextDecoder('utf-8',{fatal:true}).decode(bytes)
    const {header,records} = parse(decoded)
    if (JSON.stringify(header)!==JSON.stringify(file.header)) throw Error('Changed schema '+file.key)
    if (records.length!==file.count || !records.length) throw Error('Changed count '+file.key)
    return {...file,records}
  })
}

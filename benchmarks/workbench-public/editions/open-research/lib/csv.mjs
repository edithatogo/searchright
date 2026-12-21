// SPDX-License-Identifier: Apache-2.0
// Commas, quoted fields, literal CR/LF in quoted text and doubled quote escaping.
export function parse(text) {
  const rows = []
  let fields = [], value = '', state = 'start'
  const cell = () => { fields.push(value); value = ''; state = 'start' }
  function row() { cell(); rows.push(fields); fields = [] }
  for (let i = text.charCodeAt(0) === 0xfeff ? 1 : 0; i < text.length; i++) {
    const c = text[i]
    if (c === '\0') throw Error('Unexpected null byte')
    if (state === 'quoted') {
      if (c !== '"') value += c
      else if (text[i+1] === '"') { value += '"'; i++ }
      else state = 'closed'
    } else if (c === ',') cell()
    else if (c === '\n' || c === '\r') {
      row()
      if (c === '\r' && text[i+1] === '\n') i++
    } else if (state === 'closed') throw Error('Text after closing quote')
    else if (c === '"') {
      if (state !== 'start') throw Error('Unexpected quote')
      state = 'quoted'
    } else { value += c; state = 'plain' }
  }
  if (state === 'quoted') throw Error('Unterminated quote')
  if (fields.length || state !== 'start') row()
  if (!rows.length) throw Error('Missing header')
  const header = rows.shift()
  if (new Set(header).size !== header.length || header.some(x => !x.trim())) throw Error('Duplicate or blank header')
  return {header, records: rows.map((r, i) => {
    if (r.length !== header.length) throw Error('Wrong width at record ' + (i+1))
    return Object.fromEntries(header.map((name,j) => [name, r[j] === '' ? null : r[j]]))
  })}
}
export function csv(columns, rows) {
  function quote(v) {
    if (v == null) return ''
    let s = String(v)
    if (typeof v === 'string' && /^\s*[=+@-]/.test(s)) s = "'" + s
    return '"' + s.replaceAll('"','""') + '"'
  }
  const lines = [columns, ...rows.map(row => columns.map(k => row[k]))]
  return lines.map(r => r.map(quote).join(',')).join('\r\n') + '\r\n'
}

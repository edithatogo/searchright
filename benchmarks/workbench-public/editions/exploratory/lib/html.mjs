// SPDX-License-Identifier: Apache-2.0
import {readFileSync,writeFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
import {csv,parse} from './csv.mjs'
import assert from 'node:assert/strict'
const path=f=>new URL('../'+f,import.meta.url)
export const read=f=>readFileSync(path(f),'utf8')
export const json=f=>JSON.parse(read(f))
export const save=(f,s)=>writeFileSync(path(f),s)
export function table(name,rows){
 const fields=Object.keys(rows[0])
 const text=csv(fields,rows)
 const restored=parse(text)
 assert.equal(restored.records.length,rows.length)
 assert.deepEqual(fields,restored.header)
 save('review/'+name+'.csv',text)
}
export const esc=v=>String(v).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
export function refs(sources){
 const db=new Map(sources.map(s=>[s.id,s]))
 assert.equal(db.size,sources.length)
 return ids=>ids.map(id=>{
   const s=db.get(id)
   assert.ok(s&&new URL(s.url).protocol==='https:','Missing or invalid source '+id)
   return '<a rel="noreferrer" href="'+esc(s.url)+'">'+id+' · '+esc(s.title)+'</a>'
 }).join(' &nbsp; ')
}
export function html({title,body,css='',js=''}){
 const style=read('lib/review.css')+css
 const hash=s=>"'sha256-"+createHash('sha256').update(s).digest('base64')+"'"
 const policy="default-src 'none'; base-uri 'none'; form-action 'none'; script-src "+hash(js)+"; style-src "+hash(style)
 return '<!doctype html><html lang="en-AU"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="referrer" content="no-referrer"><meta http-equiv="Content-Security-Policy" content="'+policy+'"><title>'+esc(title)+'</title><style>'+style+'</style></head><body>'+body+'<script>'+js+'</script></body></html>\n'
}

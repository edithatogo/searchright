// SPDX-License-Identifier: Apache-2.0
import fs from 'node:fs'
import {join} from 'node:path'
import {createHash} from 'node:crypto'
import assert from 'node:assert/strict'
const [dir,out]=process.argv.slice(2)
const sha=x=>createHash('sha256').update(x).digest('hex')
const json=f=>JSON.parse(fs.readFileSync(f))
const chosen=json('input/selection.json')
const refined=json('input/refine.json')
const plain=s=>s.replaceAll('&lt;','<').replaceAll('&gt;','>').replace(/<\/?[a-z][a-z0-9]*(?:\s+[^<>]*)?\/?>/gi,' ').replaceAll('&amp;','&').replace(/\s+/gu,' ').trim()
const refs=Object.entries(chosen).map(([id,pmid])=>{
 const f=id+(refined[id+'a']?'a':'')
 const {when,query,url,rows}=json(join(dir,f+'.json'))
 const m=rows.filter(r=>r.pmid===pmid)
 assert.equal(m.length,1,id)
 const {title,doi,firstPublicationDate,abstractText,authorString}=m[0]
 assert.ok(abstractText?.length>750&&firstPublicationDate<='2025-12-31'&&doi,id)
 const abstract=plain(abstractText)
 return {id,pmid,doi,title:plain(title),author:authorString.split(',')[0],firstPublicationDate,
  url:'https://pubmed.ncbi.nlm.nih.gov/'+pmid+'/',query,endpoint:url,when,abstractHash:sha(abstract),bytes:Buffer.byteLength(abstract)}
})
assert.equal(new Set(refs.map(x=>x.pmid)).size,48)
assert.equal(new Set(refs.map(x=>x.doi)).size,48)
fs.writeFileSync(out,JSON.stringify(refs,null,2)+'\n',{flag:'wx'})

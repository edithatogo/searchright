// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
import {sheet} from './agreement.mjs'
export const hash=b=>createHash('sha256').update(b).digest('hex')
const root=new URL('../inputs/',import.meta.url)
export function loadFiles(dir=root) {
  const sums=readFileSync(new URL('SHA256SUMS',dir),'utf8').trim().split('\n')
  const files=new Map()
  for(const line of sums) {
    const entry=/^([0-9a-f]{64})  (direct|legacy|observed|reviewed)\.json$/.exec(line)
    if(!entry||files.has(entry[2]))throw Error('Invalid inventory')
    const [,sha,name]=entry,bytes=readFileSync(new URL(name+'.json',dir))
    if(hash(bytes)!==sha)throw Error('Changed file '+name)
    files.set(name,{sha,rows:JSON.parse(bytes)})
  }
  if(files.size!==4)throw Error('Incomplete catalogue')
  return Object.fromEntries(files)
}
const projects={M:'methods',R:'rare',A:'atlas'}
export function normalise(r,prefix,sha,ordinal){
  const old=prefix==='legacy'
  const project=old?r.project:projects[r.id[0]]
  if(!Object.values(projects).includes(project))throw Error('Invalid project')
  const id=prefix+'/'+r.id
  const refs=old?r.sources.map(s=>s.url):[r.source,r.FDA,r.EMA,r.EC,...r.additionalSources??[]].filter(Boolean)
  if(!refs.length||refs.some(url=>{
    const u=new URL(url)
    return u.protocol!=='https:'||u.username||u.password
  }))throw Error('Missing or invalid public link '+id)
  const pmid=old?r.typed.pmid:r.pmid
  if(pmid&&!refs.includes('https://pubmed.ncbi.nlm.nih.gov/'+pmid+'/'))throw Error('PMID disagreement '+id)
  if(!old&&project!=='atlas'&&(!r.result||!r.basis||!pmid))throw Error('Missing trial context '+id)
  if(!old&&project==='atlas'&&(!r.substance||!r.original_US))throw Error('Missing decision context '+id)
  const name=old?r.name:r.label
  const kind=old?r.kind:project==='atlas'?'authorisation':'report'
  const displayN=old?(r.typed.participants??r.typed.denominator):r.n
  const basis=old?(r.typed.basis??r.typed.unit):r.basis
  const issue=old?r.checks.map(x=>x.concern).join(' / '):r.review
  return {id,name,project,kind,pmid:pmid??null,displayN:displayN??null,basis:basis??null,
    issue:issue||null,refs:[...new Set(refs)],sha,ordinal,raw:r}
}
export function records(files,extra){
  const all=[]
  for(const [key,file] of [['legacy',files.legacy],['prior',files.reviewed],['current',extra]]){
    if(!file)continue
    if(key!=='legacy')sheet(file.rows,true)
    file.rows.forEach((r,i)=>all.push(normalise(r,key,file.sha,i+1)))
  }
  const ids=new Set(all.map(x=>x.id))
  if(ids.size!==all.length)throw Error('Repeated record')
  return all
}
export function readBatch(path){
  const bytes=readFileSync(path)
  return {rows:JSON.parse(bytes),sha:hash(bytes)}
}

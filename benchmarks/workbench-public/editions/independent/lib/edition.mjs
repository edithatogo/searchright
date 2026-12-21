// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {calculate} from '../trial/calculate.mjs'
import {csv} from './csv.mjs'
export const read=file=>readFileSync(new URL('../'+file,import.meta.url),'utf8')
const get=file=>JSON.parse(read(file+'.json'))
export const names={M:'Research Methods Laboratory',R:'RareBurden Commons',A:'Global Medicines Atlas'}
export const hash=t=>createHash('sha256').update(t).digest('hex')
export function verifyFiles(){
 for(const key of ['design','collection','direct','verified','assessed']){
   const rows=read('trial/'+key+'.sha256').trim().split('\n')
   assert.ok(rows.length)
   for(const line of rows){
     const [expected,file]=line.split('  ')
     assert.match(file,/^(trial|results|input)\/[\w-]+\.json$/)
     assert.equal(hash(read(file)),expected,file)
   }
 }
}
const link=s=>{
 const url=new URL(s)
 assert.ok(url.protocol==='https:'&&!url.username&&!url.password&&!url.search)
 return s
}
export function assemble(){
 verifyFiles()
 const plan=get('trial/plan'),allocation=get('trial/assignment'),pairs=get('trial/pairs')
 const record=get('trial/record'),jobs=get('trial/jobs'),novelty=get('input/novelty')
 assert.deepEqual(record.jobs,jobs)
 const timing=calculate(record,get('trial/previous'),novelty)
 assert.deepEqual(timing,get('trial/results'))
 const extra=['additional','location','oncology','atlas-checks','methods-checks','rare-checks'].flatMap(x=>get('results/'+x))
 extra.forEach(x=>link(x.url))
 const raw=get('input/sources'),sources=get('input/verified'),ids=get('input/selection')
 const decisions=get('input/decisions')
 assert.equal(sources.length,48)
 assert.equal(new Set(sources.map(x=>x.doi)).size,48)
 assert.equal(new Set(sources.map(x=>x.pmid)).size,48)
 assert.equal(decisions.length,8)
 const groups=Object.keys(names).flatMap(k=>['W','D'].map(r=>get('results/'+k+r))).flat()
 assert.equal(groups.length,24)
 const totals={retained:0,qualified:0,corrected:0,unresolved:0}
 const cases=plan.cases.map((c,i)=>{
   const j=Math.floor(i/2),t=pairs[j],id=c.id,w=id.endsWith('W')
   assert.equal(id,t[0]+(j%4+1)+(i%2?'D':'W'))
   const start=1+3*(allocation[j]^(i%2))
   assert.deepEqual([c.topic,c.studies,c.question],t.slice(start,start+3))
   const g=groups.find(x=>x.id===id)
   for(const k of ['first','second','decision','rival','test'])assert.ok(g[k]?.trim())
   const trial=[1,2].map(n=>{
     const s=sources.find(v=>v.id===id+n),orig=raw.find(v=>v.id===id+n)
     assert.equal(s.pmid,ids[s.id]);assert.equal(s.pmid,orig.pmid);assert.equal(s.when,orig.when)
     assert.equal(link(s.url),'https://pubmed.ncbi.nlm.nih.gov/'+s.pmid+'/')
     assert.ok(s.firstPublicationDate<=plan.cutoff)
     return {...s,seen:novelty.priorIdentifiers.includes(s.id)}
   })
   if(w){
     assert.equal(g.identity,trial.map(r=>r.pmid).join(' '))
     assert.ok(g.review&&Object.hasOwn(totals,g.disposition))
     totals[g.disposition]++
   }
   const decision=decisions.find(d=>d.id===id)
   assert.equal(!!decision,id[0]==='A')
   if(decision){link(decision.url);if(decision.related)link(decision.related)}
   const thread=w?link(jobs.find(v=>v.id===id[0]).url):''
   return {...c,...g,trial,reg:decision,thread,extra:extra.filter(x=>x.id===id)}
 })
 assert.equal(cases.length,24)
 assert.equal(new Set(cases.map(x=>x.id)).size,24)
 assert.ok(extra.every(e=>cases.some(c=>c.id===e.id)))
 return {cases,totals,timing}
}
export function table({cases}){
 const rows=cases.map(({reg,trial,extra,...x})=>({...x,firstURL:trial[0].url,secondURL:trial[1].url,
  prior:trial.filter(t=>t.seen).map(t=>t.pmid).join(' '),approval:reg?.date,scope:reg?.scope,
  FDA:reg?.url,more:[reg?.related,...extra.map(s=>s.url)].filter(Boolean).join(' | ')}))
 return csv(Object.keys(rows[0]),rows)
}

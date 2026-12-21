// SPDX-License-Identifier: Apache-2.0
import {json,read} from './html.mjs'
import {calculate} from '../trial/calculate.mjs'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'

export function snapshot(){
 const plan=json('trial/plan.json'),log=json('trial/log.json')
 for(const file of ['plan','direct','review']){
  const entries=read('trial/'+file+'.sha256').trim().split('\n')
  const wanted=file==='plan'?['trial/plan.json']:['A','M','R'].map(k=>'data/'+k+'-'+file+'.json')
  assert.deepEqual(entries.map(s=>s.slice(66)),wanted)
  for(const s of entries)assert.equal(createHash('sha256').update(read(s.slice(66))).digest('hex'),s.slice(0,64))
 }
 const categories={H:'Hypothesis',C:'Contradiction',E:'Overlooked evidence'}
 const sources=json('data/analysis-sources.json'),cards=[],direct=[]
 for(const [project,name,question] of plan.topics){
   const first=json('data/'+project+'-direct.json'),review=json('data/'+project+'-review.json')
   const ids=['H1','H2','C1','C2','E1','E2'].map(id=>project+id).sort()
   assert.deepEqual(review.leads.map(r=>r.id).sort(),ids)
   assert.deepEqual(first.leads.map(r=>r.id).sort(),ids)
   const job=log.jobs.find(j=>j.id===project)
   assert.match(job.url,/^https:\/\/workbench\.invalid\/science\/workbench\/projects\/[0-9a-f-]+\/threads\/[0-9a-f-]+$/)
   sources.push(...first.sources,...review.sources)
   const baseline=first.leads.map(d=>({...d,project,name,category:categories[d.id[1]]}))
   direct.push(...baseline)
   for(const c of review.leads){
     assert.ok(['overlap','added','held'].includes(c.status))
     assert.ok(c.matched.every(id=>ids.includes(id)))
     if(c.status==='overlap')assert.ok(c.matched.length)
     cards.push({...c,project,name,question,category:categories[c.id[1]],url:job.url})
   }
 }
 const db=new Map(sources.map(s=>[s.id,s]))
 assert.equal(db.size,sources.length)
 for(const s of sources)assert.ok(s.locator&&s.family&&s.title&&new URL(s.url).protocol==='https:')
 for(const c of [...cards,...direct]){
   assert.ok(c.title&&c.decision&&c.refs.length&&c.refs.every(id=>db.has(id)&&id[0]===c.project))
 }
 for(const f of ['history','align']){
   const example=json('examples/'+f+'.json')
   for(const r of example.events??example.rows)assert.ok(db.has(r.source))
 }
 const summary=rows=>({slots:rows.length,added:rows.filter(r=>r.status==='added').length,
   overlap:rows.filter(r=>r.status==='overlap').length,held:rows.filter(r=>r.status==='held').length,
   corrections:rows.filter(r=>r.correction).length,addedWithCorrection:rows.filter(r=>r.status==='added'&&r.correction).length})
 const overall=summary(cards)
 const groups=[...plan.topics.map(([id,label])=>({id,label,...summary(cards.filter(r=>r.project===id))})),
    ...Object.entries(categories).map(([id,label])=>({id,label,...summary(cards.filter(r=>r.id[1]===id))}))]
 return {plan,log,overall,groups,cards,direct,sources,timing:calculate(log,overall.added)}
}

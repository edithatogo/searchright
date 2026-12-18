// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {snapshot} from '../lib/review.mjs'
import {read,json} from '../lib/html.mjs'
import {parse} from '../lib/csv.mjs'
const x=snapshot()
test('reproduce the verdict and time estimates from frozen comparisons',()=>{
 assert.deepEqual(json('trial/results.json'),{overall:x.overall,groups:x.groups,timing:x.timing})
 assert.equal(x.cards.length,18)
 assert.equal(x.direct.length,18)
 assert.equal(x.sources.length,51)
 assert.equal(x.cards.filter(r=>r.status==='added').length,14)
 assert.deepEqual(x.groups.slice(0,3).map(r=>r.added-r.addedWithCorrection),[2,2,2])
 assert.deepEqual(x.groups.slice(3).map(r=>r.added),[4,5,5])
 assert.equal(x.timing.substitutionNet,-439.896)
 assert.equal(x.timing.workbenchWithChecks,598.846)
 assert.equal(x.timing.ifAllSetupFree,-265.87)
 assert.equal(x.timing.elapsed,1577.386)
})
test('retain claim-level links, provenance and answer identity in both outputs',()=>{
 const html=read('review/index.html')
 const csv=f=>parse(read('review/'+f+'.csv')).records
 for(const [name,items] of [['leads',x.cards],['direct',x.direct],['sources',x.sources]]){
   const rows=csv(name)
   assert.deepEqual(rows.map(r=>r.id),items.map(r=>r.id))
   for(const row of rows){
     const expected=items.find(r=>r.id===row.id)
     if(row.refs)assert.equal(row.refs,expected.refs.join(' '))
     if(row.url){
       assert.equal(row.url,expected.url)
       assert.ok(html.includes(row.url))
     }
   }
 }
 assert.equal((html.match(/<article id=/g)||[]).length,18)
 assert.equal((read('review/lab.html').match(/type="range"/g)||[]).length,5)
 assert.ok(html.includes('Added without correction'))
})
test('common provenance cannot imply a second population',()=>{
 const cards=new Map(x.cards.map(c=>[c.id,c]))
 assert.equal(cards.get('ME1').status,'overlap')
 assert.ok(cards.get('RE1').decision.includes('45/127'))
 assert.ok(cards.get('AE1').decision.includes('unknown'))
 for(const id of ['ME2','RE1','AE1'])assert.equal(cards.get(id).correction,true)
})

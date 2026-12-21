// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {assemble,table,read} from '../lib/edition.mjs'
import {parse} from '../lib/csv.mjs'
import {calculate} from '../trial/calculate.mjs'
import {render} from '../review.mjs'
import {createHash} from 'node:crypto'
const get=s=>JSON.parse(read(s+'.json'))
const out=assemble()
test('24 distinct questions, 48 primary records, eight official decisions and balanced allocation',()=>{
 const {cases}=out
 const assignments=get('trial/assignment')
 for(let j=0;j<3;j++){
  assert.equal(assignments.slice(4*j,4*j+4).reduce((a,b)=>a+b),2)
  for(const k of ['W','D'])assert.equal(cases.filter(c=>c.id[0]==='MRA'[j]&&c.id.endsWith(k)).length,4)
 }
 assert.equal(cases.filter(x=>x.reg).length,8)
 assert.equal(cases.flatMap(x=>x.trial).filter(x=>x.seen).length,8)
 assert.deepEqual(out.totals,{corrected:3,retained:5,qualified:4,unresolved:0})
 const {records}=parse(table(out))
 assert.equal(records.length,24)
 assert.deepEqual(records.map(r=>r.id),cases.map(r=>r.id))
 assert.equal(records.filter(r=>r.thread).length,12)
})
test('timing conserves elapsed seconds, cancels collection, sums unique activity and preserves history',()=>{
 const t=out.timing
 const ms=x=>Math.round(x*1000)
 assert.equal(ms(t.active)+ms(t.excludedWait),ms(t.elapsed))
 assert.equal(ms(t.elapsed),Date.parse(t.date+'T'+t.endUTC+'Z')-Date.parse(t.date+'T'+t.startUTC+'Z'))
 assert.equal(ms(t.paired.direct)-ms(t.paired.assisted),ms(t.paired.netSaved))
 assert.equal(ms(t.paired.netSaved),-150203)
 assert.equal(ms(t.paired.directSynthesis)-ms(t.paired.verification),ms(t.sensitivity.noOperations))
 assert.equal(ms(t.operations.previousMonitoring),92587)
 const p=t.parallel
 assert.ok(p.implementationWithAll[0]<=p.implementationWithAny[0])
 assert.ok(p.implementationWithAny[0]<=p.implementationWithAny[1])
 assert.ok(p.implementationWithAny[1]<=p.implementation)
 assert.ok(t.sensitivity.noRareScaleAllSharedByTwoThirds<0)
})
test('invalid batch timing is rejected',()=>{
 for(const change of [x=>x.phases.pop(),x=>x.jobs[0].events.reverse(),x=>x.phases[0][3]=80,x=>x.jobs.pop()]){
   const r=get('trial/record');change(r)
   assert.throws(()=>calculate(r,get('trial/previous'),get('input/novelty')))
 }
})
test('review contains every link, CSP matches the script and text stays inert',()=>{
 const html=render(out)
 assert.equal(html,read('review/index.html'))
 assert.equal((html.match(/Open project batch/g)||[]).length,12)
 for(const s of out.cases.flatMap(c=>c.trial))assert.ok(html.includes(s.url))
 const script=html.split('<script>')[1].split('</script>')[0]
 assert.ok(html.includes("script-src 'sha256-"+createHash('sha256').update(script).digest('base64')+"'"))
 const edited=structuredClone(out)
 edited.cases[0].review='<b>test</b>'
 assert.ok(render(edited).includes('&lt;b&gt;test&lt;/b&gt;'))
})

// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {compute} from '../timing/calculate.mjs'
import {json,sha} from '../lib/core.mjs'
import {readFileSync} from 'node:fs'
import {parse} from '../lib/csv.mjs'
const read=name=>readFileSync(new URL('../'+name,import.meta.url),'utf8')
const log=()=>json(new URL('../timing/record.json',import.meta.url))
test('research baselines match frozen digests and twelve distinct Workbench threads',()=>{
 const rows=JSON.parse(read('research/observations.json'))
 const manifest=read('timing/direct.sha256').trimEnd().split('\n')
 assert.equal(rows.length,12)
 assert.equal(manifest.length,12)
 for(const j of log().jobs){
   assert.equal(rows.find(r=>r.id===j.id).thread,j.url)
   const path='research/'+j.id+'.json'
   assert.ok(manifest.includes(sha(read(path))+'  '+path))
 }
})
test('intervals partition elapsed time and the independent CSV sum closes to a millisecond',()=>{
 const r=compute(log()).summary
 assert.deepEqual(r,JSON.parse(read('timing/results.json')))
 const {records}=parse(read('timing/phases-ms.csv'))
 const sum=(k,col)=>records.filter(x=>k.includes(x.category)).reduce((a,b)=>a+Number(b[col]),0)
 assert.equal(sum('WSIDEVX','wall'),Math.round(1000*r.elapsed))
 assert.equal(sum('WSIDV','net'),Math.round(1000*r.activeBothRoutesAndSharedWork))
 assert.equal(sum('D','net')-sum('WV','net'),Math.round(1000*r.paired.netSaved))
 assert.equal(sum('WSIDV','net')+sum('WSIDV','gap')+sum('WSIDV','remainingWait')+sum('EX','wall'),Math.round(1000*r.elapsed))
})
test('all-project overlap is nested, service time is never credited, incomplete jobs fail',()=>{
 const a=log()
 const r=compute(a).summary
 const p=r.parallel
 for(const i of [0,1]){
   assert.ok(p.implementationDuringAllThreeProjects[i]<=p.implementationDuringAtLeastTwoProjects[i])
   assert.ok(p.implementationDuringAtLeastTwoProjects[i]<=p.implementationDuringAnyJob[i])
   assert.ok(p.implementationDuringAnyJob[i]<=r.categorySeconds.I.activeCredited)
 }
 assert.equal(p.peakBetweenRunningPolls,6)
 const noLive=structuredClone(a)
 for(const j of noLive.jobs)j.last=j.live
 const alternative=compute(noLive).summary
 assert.equal(alternative.parallel.implementationDuringAnyJob[0],0)
 assert.deepEqual(alternative.paired,r.paired)
 delete a.jobs[0].done
 assert.throws(()=>compute(a))
})
test('reject impossibly long waits and gaps that were not deducted',()=>{
 const a=log()
 a.phases[1][3]=9999
 assert.throws(()=>compute(a))
 const b=log()
 b.gaps.push(['03:46:42.000','03:47:06.000','bad'])
 assert.throws(()=>compute(b))
})

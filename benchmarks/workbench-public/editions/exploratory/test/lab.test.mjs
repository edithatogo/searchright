// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {panels,scenarios} from '../lib/lab.mjs'
test('all finite slider positions, defaults, direction and knowledge cutoffs',()=>{
 const ps=panels(scenarios())
 for(const p of ps)for(const q of p.points){
   assert.ok(q.label&&q.value&&q.detail)
   assert.doesNotMatch(JSON.stringify(q),/NaN|undefined|Infinity/)
 }
 const [s,j,b,d]=ps
 assert.match(s.points[s.initial].detail,/4, 5, 6/)
 assert.equal(j.points[j.initial].value,'25 to 40')
 assert.equal(b.points[45].value,'0.500')
 assert.equal(b.points[10].value,'1.000')
 assert.match(d.points.find(p=>p.label==='2024-09-04').value,/suspended/)
 assert.match(d.points.find(p=>p.label==='2024-09-04').detail,/No dated record yet/)
 assert.match(d.points.at(-1).value,/withdrawal effective/)
})

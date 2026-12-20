// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {validateCalendar,at,elapsed,actionTable} from '../lib/calendar.mjs'
import {readCards,load} from '../lib/study.mjs'
import {parse} from '../lib/csv.mjs'
const cases=readCards().cases
const records=load('data/actions.json')
const series=validateCalendar(records,cases)
const state=(id,d)=>at(series,d).find(s=>s.id===id)
test('requests and notifications retain the preceding recorded grant',()=>{
 assert.equal(state('A8-US-10','2021-08-27').state,'grant recorded')
 assert.equal(state('A8-US-10','2021-10-06').state,'withdrawal')
 assert.equal(state('A6-US-3','2022-06-01').state,'grant recorded')
 assert.equal(state('A6-US-3','2024-03-26').state,'withdrawal')
 assert.equal(elapsed(series,'A6-US-3','request','withdrawal').days,664)
 assert.equal(elapsed(series,'A8-US-10','announcement','withdrawal').days,40)
})
test('retain an explicit Commission action apart from the revocation field',()=>{
 assert.equal(state('A5-EU-2','2019-07-19').state,'decision recorded')
 assert.equal(state('A5-EU-2','2019-07-22').state,'revocation')
 assert.equal(elapsed(series,'A5-EU-2','decision','revocation').days,3)
 assert.equal(state('A6-EU-4','2022-05-04').actionDate,null)
 assert.equal(state('A6-EU-4','2022-09-21').actionDate,'2022-09-21')
})
test('the later myeloma combinations cannot overwrite former monotherapy',()=>{
 const x=at(series,'2025-12-31').filter(r=>r.id.startsWith('A7-'))
 assert.deepEqual(x.map(r=>r.state),['withdrawal','nonrenewal','grant recorded','grant recorded','grant recorded'])
 assert.equal(x.filter(r=>r.source==='A7-7').length,2)
 assert.equal(parse(actionTable(series)).records.length,21)
})
test('wrong authority, accidental merger, repeated actions and invalid dates fail',()=>{
 const corrupt=[
    e=>e[0].source='M5-1',e=>e[0].source='A5-1',
    e=>e.push({...e[0],date:'2022-12-10'}),e=>e.push({...e[0]}),e=>e[1].date='2021-02-29']
 for(const change of corrupt){
   const x=structuredClone(records)
   change(x[0].events)
   assert.throws(()=>validateCalendar(x,cases))
 }
 assert.throws(()=>elapsed(series,'A5-EU-2','grant','request'))
 assert.throws(()=>elapsed(series,'A8-US-10','withdrawal','announcement'))
})

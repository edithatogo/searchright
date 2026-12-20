// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {auditDates,dateEnvelope,priorAtlas} from '../lib/atlas.mjs'
test('all combinations of plausible dates retain sign ambiguity',()=>{
  const x=dateEnvelope(['2024-03-01','2024-02-28'],['2024-02-29','2024-03-01'])
  assert.equal(x.status,'direction sensitive')
  assert.equal(x.possibilities.length,4)
  assert.deepEqual(x.directions,['EU earlier','US earlier','same date'])
  assert.deepEqual(x.range,[-1,2])
})
test('no grant date produces no signed lag',()=>{
 assert.equal(dateEnvelope([],['2020-01-01']).range,null)
 assert.throws(()=>dateEnvelope(['2020-02-30'],[]))
})
test('earlier atlas handles three different reasons for a second date',()=>{
 const {rows,counts}=priorAtlas()
 assert.deepEqual(counts,{'single pair':50,unpaired:4,'date sensitive':2})
 const lookup=id=>rows.find(x=>x.id===id)
 assert.deepEqual(lookup('legacy/products:4').envelope.range,[-31,-30])
 assert.deepEqual(lookup('prior/A2.2').envelope.range,[-423,-422])
 assert.equal(lookup('current/A1.2').alternatives.length,0)
 assert.equal(lookup('legacy/products:9').alternatives.length,0)
 assert.equal(lookup('current/A4.2').recordedGap,null)
})
test('a dated alternative requires its own basis',()=>{
 const {rows:[r]}=priorAtlas()
 const {recordedGap,envelope,...x}=r
 assert.throws(()=>auditDates([{...x,alternatives:[{side:'eu',date:'2000-01-01'}]}]))
})

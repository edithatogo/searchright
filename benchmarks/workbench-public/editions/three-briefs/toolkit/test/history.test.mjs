// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {loadFiles} from '../lib/data.mjs'
import {timeline,forxiga,gap} from '../lib/history.mjs'
const a={brand:'Alpha',type:'first',date:'2020-02-28',source:'https://www.fda.gov/',jurisdiction:'US',locator:'test',indication:'illustrative'}
const b={...a,date:'2020-03-01',jurisdiction:'EU',source:'https://www.ema.europa.eu/'}
const eu=events=>timeline(events,'Alpha','EU')
test('approval, refusal and application withdrawal are distinct',()=>{
  const events=['opinion','withdrawn application','extension','conversion','refused'].map(type=>({...b,type}))
  assert.equal(eu(events).first,null)
  assert.equal(eu([{...b,brand:'Beta'}]).first,null)
  assert.equal(eu([b,{...b,type:'withdrawn authorisation',date:'2025-01-01'}]).first,b.date)
  assert.equal(gap(timeline([a],'Alpha','US'),eu([b])),2)
  assert.throws(()=>eu([{...b,source:'https://ema.europa.eu.example.org/'}]))
  assert.throws(()=>eu([{...b,date:'2023-02-29'}]))
})
test('preserve original disagreement and human-readable adjudication separately',()=>{
  const f=forxiga(loadFiles().reviewed.rows)
  assert.equal(f.first,null)
  assert.equal(f.reviewedChoice,'2012-11-12')
  assert.ok(f.flags.includes('conflicting first dates'))
})

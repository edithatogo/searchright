// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {cumulative,outcomes} from '../lib/events.mjs'
import {json} from '../lib/core.mjs'
const close=(x,y)=>assert.ok(Math.abs(x-y)<1e-12)
const {horizon,arms}=json(new URL('../examples/events.json',import.meta.url))
test('fixed day illustration reverses the ranking by counting rule',()=>{
  const a=outcomes(arms.A,horizon),b=outcomes(arms.B,horizon)
  assert.equal(a.admissions,40);assert.equal(b.admissions,20)
  assert.equal(a.personDays,5000)
  close(a.admissionIncidence,.1);close(b.admissionIncidence,.2)
  close(a.compositeRisk,.3);close(b.compositeRisk,.25)
  close(a.naiveRiskIgnoringDeath,.125)
  assert.ok(a.observedRatePer1000Days>b.observedRatePer1000Days)
})
test('competing events with censoring and day ties',()=>{
  const {curve}=cumulative([{time:3,admitted:1,died:2,censored:1},{time:5,admitted:1,died:0,censored:1}])
  assert.equal(curve[0].atRisk,6);assert.equal(curve[1].atRisk,2)
  close(curve[1].admission,1/6+.5*.5)
  close(curve[1].death,2/6)
  for(const x of curve)close(x.admission+x.death+x.eventFree,1)
})
test('late admissions count up to horizon only and subsequent deaths are retained',()=>{
  const x={type:'synthetic',trajectories:[{n:3,visits:[2,6],until:8,reason:'death'}]}
  const a=outcomes(x,4),b=outcomes(x,8)
  assert.equal(a.admissions,3);assert.equal(b.admissions,6)
  assert.equal(a.deaths,0);assert.equal(b.deaths,3)
  assert.equal(b.deathsBeforeAdmission,0)
  assert.equal(a.compositeRisk,1)
})
test('loss of everyone before horizon leaves risk unidentified',()=>{
  const a=outcomes({type:'synthetic',trajectories:[{n:2,visits:[],until:4,reason:'withdrawn'}]},10)
  assert.equal(a.admissionIncidence,null)
  assert.equal(a.unknownFirst,2)
  assert.equal(a.compositeRisk,null)
})
test('reject ambiguous timing, unrecognised fields and duplicate times',()=>{
  const bad={n:1,visits:[3],until:3,reason:'death'}
  for(const r of [bad,{...bad,visits:[1,1]},{...bad,visits:[4]},{...bad,visits:[],name:'unexpected'}])
    assert.throws(()=>outcomes({type:'synthetic',trajectories:[r]},10))
  const t={time:5,admitted:2,died:1,censored:3}
  assert.throws(()=>cumulative([t,t]))
  assert.throws(()=>outcomes({...arms.A,type:'observed'},7))
})

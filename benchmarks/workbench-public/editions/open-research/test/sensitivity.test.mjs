// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {historicalExamples,sensitivity} from '../lib/sensitivity.mjs'
import {registry} from '../lib/provenance.mjs'
const fixture=historicalExamples(registry())
test('an established pooled count narrows plausible repeat counts',()=>{
 const {baseline,omissions}=sensitivity(fixture.get('SIMPLIFY').model)
 assert.deepEqual(baseline.range,[594,594])
 assert.deepEqual(omissions[0].change,{extraBelow:117,extraAbove:253})
})
test('a control arm is reused while cross-trial assumptions remain explicit',()=>{
 const {baseline,omissions}=sensitivity(fixture.get('APOLLO').model)
 assert.deepEqual(baseline.range,[225,347])
 assert.equal(omissions[1].change.extraAbove,77)
 assert.equal(omissions[0].change.extraBelow,77)
})
test('parent cohorts are linked to the pooled report without adding the whole cohort twice',()=>{
 const {baseline,omissions}=sensitivity(fixture.get('FIDELITY').model)
 assert.deepEqual(baseline.range,[13026,13026])
 assert.deepEqual(omissions.map(x=>x.change.extraAbove),[5674,7352])
})
test('an irrelevant assumption falls out of the irreducible conflict',()=>{
 const input={reports:['a','b','c'].map(id=>({id,n:4,basis:'fixture'})),
   links:[{type:'subset',sets:['a','c'],basis:'not necessary'},
          {type:'disjoint',sets:['a','b'],basis:'claim 1'},
          {type:'equal',sets:['a','b'],basis:'claim 2'}]}
 const s=sensitivity(input)
 assert.equal(s.baseline.status,'infeasible')
 assert.deepEqual(s.conflict.indices,[1,2])
 assert.equal(s.conflict.irreducible,true)
 assert.equal(s.omissions[0].status,'infeasible')
 assert.equal(s.omissions[1].status,'exact')
})
test('unresolved alternatives cannot be reported as exact',()=>{
 const s=sensitivity(fixture.get('APOLLO').model,{limit:1})
 assert.equal(s.baseline.status,'unresolved')
 assert.equal(s.conflict,null)
 assert.ok(s.omissions.every(x=>x.change===null))
})

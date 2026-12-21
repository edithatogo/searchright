// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {loadFiles} from '../lib/data.mjs'
import {stages,twoStudies,reconcile,examples} from '../lib/populations.mjs'
test('separate treatment and analysis, retain null',()=>{
  assert.equal(stages({assigned:100,treated:98,analysed:100}).outsideAnalysis,0)
  assert.equal(stages({entered:10,analysed:8}).neverTreated,null)
  assert.throws(()=>stages({assigned:8,analysed:10}))
  assert.throws(()=>reconcile([{id:'a'},{id:'a'}],2))
  assert.equal(reconcile([{id:'a',analysed:2},{id:'b'}],2).difference,null)
})
test('all possible overlaps of small studies and missing distinct counts',()=>{
  for(let a=1;a<=40;a++)for(let b=1;b<=40;b++){
    const unknown=twoStudies(a,b)
    assert.equal(unknown.overlap,null)
    for(let k=0;k<=Math.min(a,b);k++){
      const m=twoStudies(a,b,a+b-k)
      assert.equal(m.overlap,k)
      assert.equal(m.onlyFirst+m.onlySecond+k,m.distinct)
      assert.ok(m.distinct>=unknown.minDistinct&&m.distinct<=unknown.maxDistinct)
    }
  }
  assert.throws(()=>twoStudies(5,10,9))
  assert.throws(()=>twoStudies(5,10,16))
})
test('reconcile known public exceptions',()=>{
  const [a,b,c]=examples(loadFiles().reviewed.rows).map(x=>x.calculation)
  assert.deepEqual([a.assigned,a.excluded,a.analysed,a.difference],[13171,145,13026,0])
  assert.deepEqual([b.overlap,b.assignments,b.distinct],[253,847,594])
  assert.equal(c.neverTreated,14)
})

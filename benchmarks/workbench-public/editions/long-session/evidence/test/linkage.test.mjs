// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {create} from '../lib/store.mjs'
import {screening} from '../lib/screening.mjs'
import {partnerBounds,targetCount,linkage} from '../lib/linkage.mjs'
const b={unit:'eligible index records',eligible:10,linked:3,unlinked:12}
test('unlinked records cannot increase completion beyond 100%',()=>{
  assert.equal(partnerBounds(b).upper,100)
  assert.equal(partnerBounds({...b,unlinked:null}).upper,100)
  assert.equal(partnerBounds({...b,eligible:null}).lower,null)
  assert.throws(()=>partnerBounds({...b,unit:'services'}))
  assert.throws(()=>partnerBounds({...b,eligible:2}))
  assert.throws(()=>partnerBounds({...b,unlinked:-2}))
  assert.deepEqual(targetCount(b,51),{required:3,possible:true})
})
test('reproduce public example preserving distinct denominators',()=>{
  const db=create(undefined,undefined,[screening])
  const r=linkage(db,72)
  assert.equal(r.percent.lower.toFixed(1),'25.8')
  assert.equal(r.percent.upper.toFixed(1),'71.9')
  assert.equal(r.reflex.observed.toFixed(1),'95.9')
  assert.equal(r.possible,false)
  assert.equal(linkage(db).required,17049)
  db.close()
})

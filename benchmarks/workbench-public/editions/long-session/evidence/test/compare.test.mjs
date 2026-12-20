// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {create} from '../lib/store.mjs'
import {trials,families} from '../lib/trials.mjs'
import {compare,reuse} from '../lib/compare.mjs'
test('never add a pooled denominator twice',t=>{
  const db=create(undefined,undefined,[trials,families]); t.after(()=>db.close())
  const c=(...names)=>compare(db,names)
  assert.equal(c('DAPA-HF','DELIVER').flags.length,0)
  const j=c('31535829','deliver','Jhund pooled')
  assert.equal(j.parentTrialCount,2)
  assert.equal(j.parentN,11007)
  assert.equal(j.overlap.length,2)
  assert.deepEqual(j.flags,['shared parent trial','different outcome'])
  assert.equal(reuse(db).length,4)
  assert(c('TOPCAT','PARAGON-HF').flags.includes('different unit'))
  assert.equal(c('trials:9','PARAGON-HF').parentN,null)
  assert(c('EMPEROR pooled','EMPEROR-Reduced').flags.includes('missing structured measure'))
  assert.equal(c('pairs:23','TOPCAT').parentN,null)
  assert(c('LEADER','27295427').flags.includes('duplicate report'))
  assert.throws(()=>c('no such study','TOPCAT'),/unique trial/)
})

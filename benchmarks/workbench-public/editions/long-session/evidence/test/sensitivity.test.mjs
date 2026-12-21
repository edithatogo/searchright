// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {create} from '../lib/store.mjs'
import {trials,families} from '../lib/trials.mjs'
import {sensitivity,alternative} from '../lib/sensitivity.mjs'
test('paired outcome definitions do not create a new trial',t=>{
  const db=create(undefined,undefined,[trials,families,sensitivity])
  t.after(()=>db.close())
  const changes=alternative(db)
  assert.equal(changes.length,1)
  const [row]=changes
  assert.equal(row.label,'EMPEROR-Preserved')
  assert.deepEqual([row.first_hr,row.second_hr],[0.95,0.78])
  assert(row.first_includes_one&&row.second_includes_one)
  assert.equal(db.prepare('select count(*) as n from trial').get().n,54)
})

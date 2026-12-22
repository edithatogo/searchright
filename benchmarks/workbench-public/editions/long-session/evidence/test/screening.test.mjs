// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {screening,cohortRelations,auditCohorts} from '../lib/screening.mjs'
import {create} from '../lib/store.mjs'
test('multiple reports from one cohort remain separate',t=>{
  const db=create(undefined,undefined,[screening,cohortRelations])
  t.after(()=>db.close())
  const audit=(...ids)=>auditCohorts(db,ids)
  const ny=audit('sma:1','sma:3')
  assert.deepEqual(ny.flags,['overlap risk','missing count','approximate denominator'])
  assert.equal(ny.rows[0].rate,null)
  assert.equal(ny.rows[1].wilson_low,null)
  const changes=db.prepare('select * from screening_changes').all()
  assert.equal(changes.length,3)
  assert.equal(changes.find(x=>x.site==='Massachusetts').second_positive,10)
  assert.equal(audit('mld:1','mld:2').overlaps.length,1)
  assert.equal(audit('cohorts:1','cohorts:2','cohorts:3').overlaps.length,2)
  assert.equal(audit('cohorts:2','cohorts:3').decision,'review')
  assert(audit('cohorts:7','cohorts:10').flags.includes('different unit'))
  assert.throws(()=>audit('cohorts:0','sma:1'))
})

// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {create} from '../lib/store.mjs'
import {medicines,history,days} from '../lib/medicines.mjs'
test('calendar arithmetic preserves sign, unknown and leap days',()=>{
  assert.equal(days('2020-02-28','2020-03-01'),2)
  assert.equal(days('2020-03-01','2020-02-28'),-2)
  assert.equal(days(null,'2012-02-29'),null)
  assert.throws(()=>days('2019-02-29',null))
})
test('historical products include cross-market names and dated caveats',()=>{
  const db=create(undefined,undefined,[medicines])
  const get=name=>history(db,name).rows[0]
  assert.equal(get('TRIKAFTA').id,get('kaftrio').id)
  assert.equal(get('ivacaftor').us,'kalydeco')
  assert.equal(get('myozyme').eu_minus_us_days,-30)
  assert.match(get('myozyme').date_note,/28 March/)
  assert.match(get('Roctavian').date_note,/replaced/)
  assert.match(get('zynteglo').later_event,/withdrawn/)
  assert.equal(get('Oxbryta').later_event,'EU suspended')
  assert.equal(get('Zolgensma').to_conversion_days,729)
  assert.equal(get('Qalsody').reimbursement,'unknown')
  assert.throws(()=>history(db,'zolgen'))
  db.close()
})

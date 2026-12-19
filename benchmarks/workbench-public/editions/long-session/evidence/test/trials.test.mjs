// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {create} from '../lib/store.mjs'
import {trials,families,members} from '../lib/trials.mjs'

test('trial measure, enrolled population and independence checks',t=>{
  const d=create(undefined,undefined,[trials,families])
  t.after(()=>d.close())
  const get=id=>d.prepare('select * from trial where id=?').get(id)
  assert.equal(get('trials:1').active,null)
  assert.equal(get('trials:9').unit,'recurrent events')
  assert.equal(get('trials:9').participants,null)
  assert.equal(get('pairs:23').basis,'treated')
  assert.equal(get('pairs:23').participants,44)
  assert.equal(get('families:6').estimate,null)
  assert.deepEqual(members(d,'families:3').map(r=>r.label),['DAPA-HF','DELIVER'])
  assert.equal(d.prepare('select count(distinct parent) as n from family').get().n,52)
})

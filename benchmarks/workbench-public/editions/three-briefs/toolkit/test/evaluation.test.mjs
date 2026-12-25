// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {paired,payload} from '../lib/evaluation.mjs'
import {loadFiles} from '../lib/data.mjs'
import {compile} from '../lib/database.mjs'
const files=loadFiles(),before=files.direct.rows
test('hold entire family on unresolved comparator, retain misses on the denominator',t=>{
  const db=compile()
  t.after(()=>db.close())
  const result=paired(db,before,before,[])
  assert.equal(result.groups,58)
  assert.ok(result.hold.some(x=>x.ids.length===3&&x.ids.includes('M2.3')))
  assert.equal(result.tally.firstOnly,result.retained)
  assert.equal(result.delta,-1)
  assert.equal(paired(db,before,[],before).delta,1)
})
test('duplicate editions cannot be credited and report null delta',t=>{
  const db=compile(':memory:',files.reviewed)
  t.after(()=>db.close())
  const r=paired(db,before,before,before,'current')
  assert.equal(r.retained,0)
  assert.equal(r.delta,null)
})
test('prompts exclude reference values, notes and sources',()=>{
  const q=payload(before)
  assert.ok(q.every(x=>Object.keys(x).join(',')==='id,label,fields'))
  assert.throws(()=>payload([{id:'x',label:'one'}]))
  assert.throws(()=>payload([{id:'R1.1',label:'one\ntwo'}]))
})

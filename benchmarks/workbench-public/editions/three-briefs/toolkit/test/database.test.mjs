// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {compile,summary,detail,find} from '../lib/database.mjs'
import {loadFiles} from '../lib/data.mjs'
test('catalogue links and parameterised search',t=>{
  const db=compile()
  t.after(()=>db.close())
  assert.equal(summary(db).reduce((s,x)=>s+x.records,0),153)
  assert.equal(detail(db,'prior/M2.3').group.length,3)
  assert.equal(detail(db,'prior/R1.1').reported_n,1122)
  assert.equal(find(db,['Zolgensma'])[0].id,'legacy/decisions:2')
  assert.equal(find(db,["' OR 1=1 --"]).length,0)
  assert.throws(()=>db.exec('DELETE FROM citation'))
  for(const r of find(db,[]))assert.ok(detail(db,r.id).links.length)
})
test('source reuse cannot enter the independent split',t=>{
  const db=compile(':memory:',loadFiles().reviewed)
  t.after(()=>db.close())
  assert.equal(find(db,[]).length,213)
  assert.ok(summary(db).every(x=>x.candidate_new_groups===0))
})

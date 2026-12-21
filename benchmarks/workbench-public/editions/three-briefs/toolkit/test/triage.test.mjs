// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import test from 'node:test'
import {audit} from '../lib/triage.mjs'
import {loadFiles} from '../lib/data.mjs'
const f=loadFiles(),args=[f.direct.rows,f.observed.rows,f.reviewed.rows]
test('reproduces frozen scores and separates downstream adjustments',()=>{
  const r=audit(...args)
  assert.equal(r.frozen.all.match,113)
  assert.equal(r.after.all.match,115)
  assert.equal(r.exceptions,14)
  assert.equal(r.spotChecks,3)
  assert.equal(r.attention.filter(x=>x.corrections.length>0).length,3)
  const first=r.attention.find(x=>x.id==='R1.1')
  assert.deepEqual(first.corrections,[{field:'n',from:1108,to:1122}])
  assert.deepEqual(audit(...args.map(x=>[...x].reverse())).attention.map(r=>r.id).sort(),r.attention.map(r=>r.id).sort())
})
test('rejects silent correction, includes missing reports and one-sided gaps',()=>{
  const [a,b,c]=structuredClone(args)
  c.find(x=>x.id==='R1.1').review=''
  assert.throws(()=>audit(a,b,c),/Reason/)
  const missing=audit(a,b.slice(1),a)
  assert.ok(missing.attention.find(x=>x.id===a[0].id).flags.includes('absent response'))
  assert.throws(()=>audit(a,b,a.slice(1)),/inventory/)
  assert.throws(()=>audit(a,b,a,'',-1),/Invalid/)
})

// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {diff} from '../lib/diff.mjs'
import {openCatalog,search,trace} from '../lib/catalog.mjs'
test('independent of row order, flags changed evidence, retains missingness',t=>{
  const db=openCatalog();t.after(()=>db.close())
  const a=search(db).map(r=>trace(db,r.id))
  const b=structuredClone(a).reverse()
  assert.equal(diff(a,b).sameValues,93)
  assert.throws(()=>diff(a,b.concat(b[0])),/Ambiguous/)
  const by=id=>b.find(r=>r.id===id)
  const x=by('sma:1')
  x.typed.cases=34
  x.payload.confirmed_or_identified='34'
  x.id='sma:100'
  by('sma:3').typed.cases=null
  const y=by('products:2')
  y.sources.find(s=>s.role==='FDA').url='https://example.org/new'
  const result=diff(a,b)
  assert.equal(result.added.length,1)
  assert.equal(result.removed.length,1)
  assert.equal(result.moved.length,1)
  assert.equal(result.revised.length,2)
  assert.equal(result.sameValues,90)
  assert.equal(result.revised[0].typed[0].status,'now reported')
  assert.equal(result.revised[1].typed[0].status,'no longer reported')
  assert.equal(result.revised[0].raw[0].after,'34')
})

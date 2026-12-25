// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {reference,tally,prompts} from '../lib/benchmark.mjs'
import {openCatalog} from '../lib/catalog.mjs'
test('known overlaps stay within fold, check leakage of labels and URLs',t=>{
  const db=openCatalog();t.after(()=>db.close())
  const r=reference(db),byId=new Map(r.map(row=>[row.id,row]))
  assert.deepEqual(reference(db),r)
  assert.equal(new Set(r.map(x=>x.fold)).size,5)
  for(const e of db.prepare('select * from relations').all()){
    assert.equal(byId.get(e.id).component,byId.get(e.related).component)
    assert.equal(byId.get(e.id).fold,byId.get(e.related).fold)
  }
  for(const p of prompts(r)){
    assert.ok(!Object.hasOwn(p,'answers'))
    assert.ok(!p.sources)
    if(p.project==='methods')assert.equal(p.scope,undefined)
  }
  assert.equal(tally(r,r).passed,93)
  assert.equal(tally(r,[]).passed,0)
  assert.equal(tally(r,[]).missing,tally(r,r).checked)
})
test('null, omission, type mismatch, duplicates and unknowns',t=>{
  const db=openCatalog();t.after(()=>db.close())
  const r=reference(db),item=r.find(x=>x.id==='mld:1')
  const a=structuredClone(item)
  a.answers.denominator=100000
  a.answers.scale='100000'
  delete a.answers.rate
  const s=tally([item],[a])
  assert.deepEqual(s.issues.map(i=>i.reason),['outside recorded scope','omitted','disagreement'])
  assert.equal(s.componentsPassed,0)
  assert.throws(()=>tally(r,[a,a]),/Duplicate/)
  assert.throws(()=>tally(r,[{id:'missing'}]),/Unexpected/)
  assert.throws(()=>tally(r,[{...item,answers:{leak:1}}]),/Unknown/)
})

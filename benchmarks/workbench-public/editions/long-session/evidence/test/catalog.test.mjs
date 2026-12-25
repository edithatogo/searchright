// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {openCatalog,summary,search,trace} from '../lib/catalog.mjs'
test('all ratings and references can be traced to exact input rows',()=>{
  const db=openCatalog(),all=search(db)
  assert.equal(all.length,93)
  assert.equal(new Set(all.map(a=>a.id)).size,93)
  assert.equal(summary(db).citations.total,125)
  for(const item of all){
    const row=trace(db,item.id)
    assert.equal(row.typed.id,item.id)
    assert.equal(row.sha256.length,64)
    assert.equal(item.checks,row.checks.length)
    assert.ok(row.sources.length)
    for(const r of row.relationships){
      const back=trace(db,r.related).relationships
      assert.ok(back.some(x=>x.related===row.id&&x.direction!==r.direction))
    }
  }
  assert.equal(search(db,['KAFTRIO','ivacaftor'],'atlas').length,1)
  assert.equal(search(db,['KAFTRIO'],'rare').length,0)
  assert.equal(search(db,['%___']).length,0)
  assert.throws(()=>trace(db,"' or 1=1 --"))
  assert.throws(()=>search(db,[],'other'))
  db.close()
})

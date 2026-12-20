// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {openCatalog} from '../lib/catalog.mjs'
import {dossier,list} from '../lib/dossiers.mjs'
test('topic navigation retains attribution and does not multiply shared populations',t=>{
  const db=openCatalog();t.after(()=>db.close())
  const all=list(db)
  assert.equal(all.length,5)
  assert.equal(all.filter(t=>t.projects.length===3).length,2)
  const a=dossier(db,'sma')
  assert.deepEqual(a.overlap.map(r=>[r.left_id,r.right_id]),[['sma:1','sma:3'],['sma:2','sma:4']])
  assert.equal(a.sources.filter(s=>s.project==='atlas').length,1)
  assert.equal(a.sources.filter(s=>s.project==='rare').length,6)
  for(const item of all){
    const d=dossier(db,item.topic)
    assert.equal(d.sources.length,new Set(d.sources.map(s=>s.id)).size)
    assert.ok(d.sources.every(s=>s.sources.length))
  }
  assert.throws(()=>dossier(db,'toString'))
})

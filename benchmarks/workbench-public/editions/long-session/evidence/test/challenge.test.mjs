// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {challenge} from '../lib/challenge.mjs'
import {openCatalog} from '../lib/catalog.mjs'
import {reference,tally} from '../lib/benchmark.mjs'
test('seeded errors are isolated, sources stay unchanged',t=>{
  const db=openCatalog();t.after(()=>db.close())
  const r=reference(db)
  const result=challenge(r)
  assert.equal(result.mutations,13)
  assert.equal(result.detected,13)
  assert.equal(result.unseededFlags,0)
  assert.equal(result.affectedComponents,13)
  assert.equal(tally(reference(db),r).issues.length,0)
  assert.equal(result.detection.filter(x=>x.reason==='outside recorded scope').length,3)
})

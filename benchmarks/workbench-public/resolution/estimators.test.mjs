// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {explain} from './estimators.mjs'
import {readFileSync as read} from 'node:fs'
test('a rounded match cannot validate a survival estimate and disagreement cannot refute one',()=>{
 const raw=read(new URL('data/M.txt',import.meta.url),'utf8').split('\n')[0]
 const key=JSON.parse(read(new URL('data/M.estimators.json',import.meta.url)))
 const rows=explain(raw,key)
 assert.equal(rows.length,6)
 assert.equal(rows[0].crudePercent.toFixed(1),'21.4')
 assert.equal(rows[2].crudePercent.toFixed(0),'28')
 assert.ok(rows.every(r=>r.needsEstimatorCheck&&!r.arithmeticDisagreement))
 key[0].method='crude'
 assert.equal(explain(raw,key)[0].arithmeticDisagreement,true)
 key[1].total=948
 assert.throws(()=>explain(raw,key))
 assert.throws(()=>explain(raw,key.slice(1)))
})

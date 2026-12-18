// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import test from 'node:test'
import {compile} from '../lib/database.mjs'
import {effects,contrast} from '../lib/effects.mjs'
test('source mapping and incompatible estimands',t=>{
 const db=compile()
 t.after(()=>db.close())
 const rows=effects(db)
 assert.equal(rows.length,22)
 assert.equal(new Set(rows.map(r=>r.id)).size,20)
 const checks=(...ids)=>contrast(db,ids).flags
 assert.deepEqual(checks('M1.3#1','M1.3#2'),['shared source group','different outcome'])
 assert.ok(checks('M2.1#1','M2.3#2').includes('shared source group'))
 assert.ok(checks('M1.1#1','M1.4#1').includes('different level'))
 assert.ok(checks('M4.1#1','M4.2#1').includes('missing interval'))
 assert.ok(checks('M5.2#1','M5.3#1').includes('different start'))
 assert.throws(()=>checks('M4.1#1','M4.1#1'))
})

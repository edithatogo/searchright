// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {parse} from '../lib/csv.mjs'
import {compile} from '../lib/database.mjs'
import {loadFiles} from '../lib/data.mjs'
import {packageData} from '../lib/extract.mjs'
test('export links every edition without filling missing dates or counts',t=>{
 const db=compile(':memory:',loadFiles().reviewed)
 t.after(()=>db.close())
 const files=packageData(db)
 assert.equal(parse(files['index.csv']).records.length,213)
 const decisions=parse(files['decisions.csv']).records
 assert.equal(decisions.length,56)
 assert.ok(decisions.every(r=>r.FDA))
 assert.equal(decisions.find(x=>x.id==='prior/A5.4').eu_minus_us_days,null)
 const studies=parse(files['studies.csv']).records
 assert.equal(studies.find(x=>x.id==='prior/M1.1').n,null)
 assert.ok(studies.every(x=>x.source.includes(x.pmid)))
 assert.equal(JSON.parse(files['records.json']).length,213)
})

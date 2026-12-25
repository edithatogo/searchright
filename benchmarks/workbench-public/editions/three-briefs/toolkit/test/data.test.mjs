// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {loadFiles,records,normalise} from '../lib/data.mjs'
test('each edition retained once with source and population labels',()=>{
  const files=loadFiles(),all=records(files)
  assert.equal(all.length,153)
  assert.ok(all.every(r=>r.refs.length&&r.name&&r.ordinal>0&&r.sha.length===64))
  const get=id=>all.find(r=>r.id===id)
  assert.equal(get('prior/R1.1').displayN,1122)
  assert.equal(get('prior/M1.3').displayN,null)
  assert.equal(get('legacy/mld:1').displayN,null)
  assert.equal(get('legacy/mld:2').displayN,109259)
  assert.equal(records(files,files.reviewed).length,213)
})
test('discard malformed records before merging',()=>{
  const r=loadFiles().reviewed.rows[0]
  const ingest=x=>normalise({...r,...x},'current','a'.repeat(64),1)
  assert.throws(()=>ingest({pmid:'33333333'}),/PMID/)
  assert.throws(()=>ingest({source:'http://example.com'}),/public/)
  assert.throws(()=>ingest({basis:''}),/context/)
})

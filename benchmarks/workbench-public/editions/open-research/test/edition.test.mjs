// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {mkdtempSync,rmSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {checkExercises,checkPacket} from '../lib/edition.mjs'
import {trainingPack,studentFiles,publish,checkRelease} from '../lib/workspace.mjs'
import {inMemory} from '../lib/relational.mjs'
test('checked exercise, reviewer and audit edition match live generator',()=>{
 const current=checkExercises()
 assert.equal(current.packet,trainingPack().model.packet.fingerprint)
 assert.equal(current.student.files,2)
 assert.equal(current.audit.files,3)
})
test('a valid release with different inputs must fail the coordinated check',t=>{
 const root=mkdtempSync(join(tmpdir(),'study-'))
 t.after(()=>rmSync(root,{force:true,recursive:true}))
 const base=studentFiles(trainingPack().model)
 const other=studentFiles(trainingPack(undefined,'different-seed').model)
 const dir=join(root,'other')
 const manifest=publish(dir,other)
 assert.deepEqual(checkRelease(dir),manifest)
 assert.throws(()=>checkPacket(dir,base),/Stale/)
 assert.throws(()=>checkPacket(dir,{}),/count/)
})
test('the SQL example store exposes raw and missingness-aware contrasts',()=>{
 const db=inMemory()
 try{
   const rows=db.prepare("SELECT * FROM examples WHERE kind='robustness'").all()
   assert.equal(rows.length,4)
   const row=rows.find(r=>r.id==='denominators')
   const result=JSON.parse(row.result)
   assert.equal(result.results[1].rows[1].treatment.events,122)
   assert.equal(result.results[1].rows[1].nestedDirection,'unresolved')
 }finally{db.close()}
})

// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {mkdtempSync,rmSync,writeFileSync,readFileSync,readdirSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {DatabaseSync} from 'node:sqlite'
import {verifyIndex,saveIndex,inMemory,chain,searchIndex,withVerified} from '../lib/relational.mjs'

function workspace(t){
 const dir=mkdtempSync(join(tmpdir(),'evidence-index-test-'))
 t.after(()=>rmSync(dir,{recursive:true,force:true}))
 return {file:join(dir,'test.sqlite'),dir}
}
test('offline build verifies content against a fresh import and is read-only after opening',t=>{
 const {file,dir}=workspace(t)
 const r=saveIndex(file)
 assert.equal(r.tables.historical.n,213)
 assert.equal(r.tables.prior_date_pairs.n,56)
 assert.ok(r.tables.investigations.n>=3)
 assert.equal(r.integrity,'ok')
 assert.deepEqual(verifyIndex(file),r)
 const s=saveIndex(join(dir,'test2.sqlite'))
 assert.equal(s.logical,r.logical)
 assert.equal(s.sha256,r.sha256)
 assert.throws(()=>withVerified(file,db=>db.exec('DELETE FROM historical')),/readonly/i)
 assert.deepEqual(verifyIndex(file),r)
})
test('the current case sources and earlier rows are separately navigable',t=>{
 const {file}=workspace(t)
 saveIndex(file)
 const x=chain(file,'M1.1')
 assert.equal(x.decision.id,'M1')
 assert.deepEqual(x.support.map(s=>s.fact),['M1-3','M1-4'])
 const cited=chain(file,'M1-3')
 assert.ok(cited.support.every(x=>x.fact==='M1-3'))
 assert.equal(chain(file,'R1').decision.id,'R1')
 const prior=chain(file,'current/R2.2')
 assert.ok(prior.related.some(x=>x.related==='legacy/pairs:11'&&x.blocks))
 assert.equal(prior.record.reported,164)
 assert.ok(searchIndex(file,['COAPT','admission']).some(x=>x.id==='M1'))
 assert.deepEqual(searchIndex(file,["doesn't match anything"]),[])
 assert.throws(()=>chain(file,'absent'),/Unknown evidence/)
 assert.throws(()=>searchIndex(file,[]),/terms/)
})
test('valid SQLite changed outside the importer fails logical checks',t=>{
 const {file}=workspace(t)
 saveIndex(file)
 const db=new DatabaseSync(file)
 try{
   db.exec("UPDATE extracts SET finding='different' WHERE id='R1-1'")
   assert.equal(db.prepare('PRAGMA integrity_check').get().integrity_check,'ok')
 }finally{db.close()}
 assert.throws(()=>verifyIndex(file),/Source mismatch in extracts/)
})
test('schema addition fails exact-edition verification',t=>{
 const {file}=workspace(t)
 saveIndex(file)
 const db=new DatabaseSync(file)
 try{db.exec('CREATE TABLE unrelated (x INT)')}finally{db.close()}
 assert.throws(()=>verifyIndex(file),/Schema has changed/)
})
test('the writer preserves prior content on path collision and removes only its own scratch',t=>{
 const {file,dir}=workspace(t)
 writeFileSync(file,'original edition')
 assert.throws(()=>saveIndex(file),/EEXIST/)
 assert.equal(readFileSync(file,'utf8'),'original edition')
 assert.deepEqual(readdirSync(dir),['test.sqlite'])
})
test('a key cannot cite a fact from a different investigation',()=>{
 const db=inMemory()
 try{
   db.exec('PRAGMA query_only=OFF')
   assert.throws(()=>db.exec("INSERT INTO evidence_options VALUES ('M1.1','M1',5,'R1-1')"),/foreign key/i)
 }finally{db.close()}
})

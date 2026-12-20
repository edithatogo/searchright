// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {DatabaseSync} from 'node:sqlite'
import {readFileSync,mkdtempSync,rmSync,readdirSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {create,checkUrl,publish} from '../lib/store.mjs'
import {digest} from '../lib/sources.mjs'
test('raw records have a durable row locator and every citation is attached',t=>{
  const db=create()
  t.after(()=>db.close())
  assert.equal(db.prepare('PRAGMA foreign_keys').get().foreign_keys,1)
  const evidence=db.prepare('SELECT * FROM provenance WHERE id=?').get('families:1')
  assert.equal(evidence.ordinal,1)
  assert.equal(evidence.file,'trial-families.csv')
  assert.equal(JSON.parse(evidence.payload).pmid,'31535829')
  assert.equal(db.prepare('select count(distinct id) as n from citation').get().n,93)
  assert.equal(db.prepare('select count(*) as n from citation').get().n,125)
  assert.throws(()=>db.exec('delete from record'),/readonly/)
})
test('a failed downstream check leaves nothing at destination',t=>{
  const dir=mkdtempSync(join(tmpdir(),'release-test-'))
  t.after(()=>rmSync(dir,{recursive:true,force:true}))
  const path=join(dir,'current.db')
  const bad=d=>d.exec("insert into citation values ('absent','test','https://example.org/')")
  assert.throws(()=>publish(path,undefined,[bad]),/FOREIGN KEY/)
  assert.deepEqual(readdirSync(dir),[])
  const success=publish(path)
  assert.equal(digest(readFileSync(path)),success.sha256)
  assert.throws(()=>publish(path),/EEXIST/)
  assert.equal(digest(readFileSync(path)),success.sha256)
  const db=new DatabaseSync(path,{readOnly:true})
  assert.equal(db.prepare('select sum(row_count) as n from edition').get().n,93)
  db.close()
})
test('citations reject credentials and nonweb protocols',()=>{
  for(const s of ['https://person@example.org/','file:///a','http://example.org'])assert.throws(()=>checkUrl(s))
})

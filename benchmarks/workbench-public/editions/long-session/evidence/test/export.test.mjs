// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {mkdtempSync,rmSync,readFileSync,writeFileSync,appendFileSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {openCatalog} from '../lib/catalog.mjs'
import {digest} from '../lib/sources.mjs'
import {exportNew,validate} from '../lib/export.mjs'
test('export validates data, fails closed on modification and refuses overwrite',t=>{
  const root=mkdtempSync(join(tmpdir(),'review-')),dir=join(root,'packet')
  const db=openCatalog()
  t.after(()=>{db.close();rmSync(root,{recursive:true})})
  const r=exportNew(db,dir)
  assert.equal(r.records,93)
  assert.equal(r.files,12)
  assert.throws(()=>exportNew(db,dir),/EEXIST/)
  assert.deepEqual(r,validate(dir))
  const file=join(dir,'review.csv'),sums=join(dir,'SHA256SUMS')
  const old=digest(readFileSync(file))
  appendFileSync(file,'unrecorded change')
  assert.throws(()=>validate(dir),/Hash mismatch/)
  writeFileSync(sums,readFileSync(sums,'utf8').replace(old,digest(readFileSync(file))))
  assert.throws(()=>validate(dir),/disagrees/)
  writeFileSync(join(dir,'unexpected.txt'),'untracked')
  assert.throws(()=>validate(dir),/inventory/)
})

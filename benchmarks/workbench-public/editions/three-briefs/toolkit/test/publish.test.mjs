// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import test from 'node:test'
import {tmpdir} from 'node:os'
import {mkdtempSync,rmSync} from 'node:fs'
import {join} from 'node:path'
import {saveNew,inspect} from '../lib/publish.mjs'
test('snapshot verified and cannot overwrite',t=>{
 const dir=mkdtempSync(join(tmpdir(),'evidence-'))
 t.after(()=>rmSync(dir,{recursive:true}))
 const path=join(dir,'sample.sqlite')
 const a=saveNew(path)
 assert.equal(a.records,153)
 assert.throws(()=>saveNew(path),/EEXIST/)
 assert.deepEqual(a,inspect(path))
})

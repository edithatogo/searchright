// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {mkdtempSync,rmSync,cpSync,writeFileSync,readFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'
import {inputs,root} from '../lib/sources.mjs'
test('prior releases are preserved by hash and row count',()=>{
  const files=inputs()
  assert.equal(files.length,9)
  assert.equal(files.flatMap(x=>x.records).length,93)
})
test('reject changed content, count, schema or duplicate paths',t=>{
  const temp=mkdtempSync(join(tmpdir(),'evidence-test-'))
  t.after(()=>rmSync(temp,{recursive:true,force:true}))
  cpSync(root,temp,{recursive:true})
  const index=join(temp,'index.json'), saved=readFileSync(index,'utf8')
  for (const mutate of [r=>r.files[0].count++,r=>r.files[1].header.reverse(),
    r=>r.files.push(r.files[0]),r=>r.files[0].key='../outside']){
    const x=JSON.parse(saved)
    mutate(x)
    writeFileSync(index,JSON.stringify(x))
    assert.throws(()=>inputs(temp))
  }
  writeFileSync(index,saved)
  writeFileSync(join(temp,'pairs.csv'),'modified')
  assert.throws(()=>inputs(temp),/Changed input/)
})

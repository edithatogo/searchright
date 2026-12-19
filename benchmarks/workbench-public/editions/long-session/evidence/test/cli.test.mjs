// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {fileURLToPath} from 'node:url'
import {tmpdir} from 'node:os'
const cli=fileURLToPath(new URL('../bin/evidence.mjs',import.meta.url))
function call(...args){
  return spawnSync(process.execPath,[cli,...args],{encoding:'utf8',cwd:tmpdir()})
}
function read(...args){
  const result=call(...args)
  assert.equal(result.status,0,result.stderr)
  return JSON.parse(result.stdout)
}
test('portable command entry points',()=>{
  assert.match(call('help').stdout,/Usage/)
  assert.equal(read('summary').integrity,'ok')
  assert.equal(read('compare','DAPA-HF','Jhund pooled').parentN,11007)
  assert.equal(read('medicine','Kaftrio').rows[0].us,'trikafta')
  assert.equal(read('partners','72').possible,false)
  assert.equal(read('search','--project','rare','minnesota')[0].id,'cohorts:7')
  assert.ok(read('issues','atlas').every(x=>x.project==='atlas'))
  assert.equal(read('screen','sma:1','sma:3').decision,'hold')
  assert.equal(read('show','cohorts:7').typed.denominator,67835)
  assert.equal(read('families').length,4)
  assert.ok(read('definitions').length>0)
  assert.ok(read('changes').length>0)
})
test('argument errors produce no JSON output',()=>{
  for(const args of [['unknown'],['partners',''],['partners','101'],['screen','sma:1'],['search','--project'],['verify']]){
    const r=call(...args)
    assert.equal(r.status,2)
    assert.equal(r.stdout,'')
  }
})

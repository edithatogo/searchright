// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {fileURLToPath} from 'node:url'
import {tmpdir} from 'node:os'
const entry=fileURLToPath(new URL('../bin/review.mjs',import.meta.url))
const input=n=>fileURLToPath(new URL('../inputs/'+n+'.json',import.meta.url))
function run(...a){return spawnSync(process.execPath,[entry,...a],{cwd:tmpdir(),encoding:'utf8'})}
function read(...a){
 const r=run(...a)
 assert.equal(r.status,0,r.stderr)
 return JSON.parse(r.stdout)
}
test('CLI reads packaged data independently of cwd',()=>{
 assert.equal(read('show','prior/R1.1').reported_n,1122)
 assert.equal(read('compare','M2.1#1','M2.3#2').flags[0],'shared source group')
 assert.equal(read('overlap','370','477','594').overlap,253)
 assert.equal(read('examples').length,4)
 assert.equal(read('audit',input('direct'),input('observed'),input('reviewed')).exceptions,14)
 assert.equal(read('questions',input('direct')).length,60)
 assert.equal(read('paired','prior',input('direct'),input('direct'),input('direct')).delta,0)
 assert.equal(read('prior-check').after.all.match,115)
})
test('errors stay out of data output',()=>{
 for(const args of [['compare','M1'],['overlap','0','9'],['show','unknown'],['unknown']]){
   const r=run(...args)
   assert.equal(r.status,2)
   assert.equal(r.stdout,'')
 }
})

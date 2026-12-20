// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {appendFileSync,mkdtempSync,rmSync} from 'node:fs'
import {base,load} from '../lib/study.mjs'
function run(args,ok=true){
 const r=spawnSync(process.execPath,[join(base,'evidence.mjs'),...args],{cwd:tmpdir(),encoding:'utf8'})
 assert.equal(r.status,ok?0:1,r.stderr)
 return ok?JSON.parse(r.stdout):r.stderr
}
test('fresh export, verify, collision and mismatch',t=>{
 const tmp=mkdtempSync(join(tmpdir(),'batch-test-'))
 t.after(()=>rmSync(tmp,{recursive:true,force:true}))
 const dir=join(tmp,'new')
 const out=run(['export',dir])
 assert.deepEqual(out,run(['verify',dir]))
 assert.deepEqual(out,load('analysis.receipt.json'))
 assert.match(run(['export',dir],false),/EEXIST/)
 appendFileSync(join(dir,'families.csv'),'changed')
 assert.match(run(['verify',dir],false),/mismatch/)
})
test('cases, source family and date scope',()=>{
 const r=run(['summary'])
 assert.equal(r.questions,12)
 assert.equal(r.sourceRows,70)
 assert.equal(r.actions,21)
 assert.equal(run(['case','R5']).families.length,4)
 assert.equal(run(['family','MINT']).records.length,3)
 assert.equal(run(['asof','2025-12-31']).length,10)
 assert.equal(run(['days','A6-US-3','request','withdrawal']).days,664)
 assert.match(run(['case','R35'],false),/Unknown/)
 assert.match(run(['family'],false),/Usage/)
})
test('external scenarios and contaminated split',()=>{
 const example=tag=>run([tag,join(base,'examples',tag+'.json')])
 assert.equal(example('margin').boundary.intervalBelowMargin,true)
 assert.deepEqual(example('membership').overlap,[10,17])
 assert.equal(example('paired').paired,18)
 const r=example('split')
 assert.equal(r.blocked,1)
 assert.ok(r.components.find(x=>x.leak).members.includes('M8-5'))
})

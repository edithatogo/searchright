// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {base,load,inputs} from '../lib/study.mjs'
import {sha} from '../lib/core.mjs'
import {overlap,replay,calculate} from '../timing/calculate.mjs'

test('replay reproduces elapsed time, route totals and history',()=>{
 const result=replay()
 assert.deepEqual(result,load('timing/results.json'))
 const {W,D,I,S,V}=result.categorySeconds
 const ms=n=>Math.round(n*1000)
 const sum=xs=>xs.reduce((s,x)=>s+ms(x),0)
 assert.equal(sum([W,D,I,S,V].map(x=>x.wall)),ms(result.elapsed))
 assert.equal(sum([result.toolLatency,result.estimatedGaps,result.activeBothRoutesAndSharedWork]),ms(result.elapsed))
 assert.equal(ms(D.activeCredited)-sum([W.activeCredited,V.activeCredited]),ms(result.paired.netSaved))
 assert.equal(ms(result.paired.netSaved),6922)
 assert.equal(ms(result.previous.netSaved),-422988)
 assert.equal(ms(result.operations.preparation+result.operations.batchDispatch+result.operations.statusPermissionsAndRecovery),ms(W.activeCredited))
 assert.equal(ms(result.sensitivity.allCommonDesignToAssistedNetSaved),-30615)
 assert.equal(sum(Object.values(result.parallel.byProject).map(x=>x.directSeconds)),ms(D.activeCredited))
 for(let k=0;k<2;k++){
   const p=result.parallel
   assert.ok(I.activeCredited>=p.implementationDuringAnyJob[k])
   assert.ok(p.implementationDuringAnyJob[k]>=p.implementationDuringAtLeastTwoProjects[k])
   assert.ok(p.implementationDuringAtLeastTwoProjects[k]>=p.implementationDuringAllThreeProjects[k])
 }
})
test('replayed answers and source files match direct freeze, routes and review counts',()=>{
 const manifest=readFileSync(join(base,'timing/direct.sha256'),'utf8').trim().split('\n')
 assert.deepEqual(manifest.map(s=>s.slice(66)),inputs().map(n=>'research/'+n))
 for(const line of manifest)assert.equal(sha(readFileSync(join(base,line.slice(66)))),line.slice(0,64))
 const model=load('comparisons/comparisons.json')
 assert.equal(model.counts.questions,12)
 assert.deepEqual(model.counts.totals,{retained:4,qualified:5,corrected:3,unresolved:0})
 for(const j of load('timing/jobs.json')){
   const cases=model.cases.filter(c=>c.project===j.id)
   assert.equal(cases.length,4)
   assert.ok(cases.every(c=>c.native.thread===j.url))
 }
})
test('overlap merges concurrent windows, clips gaps and counts each project once',()=>{
 const phase={a:0,b:1000},windows=[[[0,750],[500,800]],[[300,850]],[[600,1150]]],gaps=[[670,700]]
 assert.deepEqual([1,2,3].map(n=>overlap(phase,windows,gaps,n)),[970,520,170])
 assert.equal(overlap({a:0,b:200},windows,gaps,2),0)
 assert.equal(overlap(phase,[[[50,50]]],[],1),0)
})
test('timing rejects reversed, oversized and inconsistent events',()=>{
 for(const f of [r=>r.jobs[0].done=r.jobs[0].sent,r=>r.phases[1][3]=9999,r=>r.gaps[0].reverse(),
   r=>r.jobs[0].approval[0]='invalid',r=>r.jobs[0].id='R',r=>r.phases.pop()]){
   const r=load('timing/record.json')
   f(r)
   assert.throws(()=>calculate(r,load('timing/previous.json')))
 }
})

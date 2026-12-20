// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {caseGraph,pairedRows,paired,budget} from '../lib/paired.mjs'
import {prepare,responseTemplate} from '../lib/benchmark.mjs'
import {json} from '../lib/core.mjs'
const ids=['M1','R1','A1']
const cases=ids.map(k=>json(new URL('../research/'+k+'.json',import.meta.url)))
const keys=ids.flatMap(k=>json(new URL('../data/'+k+'-claims.json',import.meta.url)))
const g=caseGraph(cases)
const x=['M1','M1','M1','R1'].map((k,i)=>({id:'x'+i,case:k,expected:'supported',anchored:i===3,correct:i===3}))
const y=x.map(r=>({...r,anchored:!r.anchored,correct:!r.correct}))
test('group and question differences can give different answers',()=>{
 const d=pairedRows(x,y,g)
 assert.equal(d.groupChange,0)
 assert.equal(d.claimChange,.5)
 assert.equal(d.completeGroupChange,0)
 assert.deepEqual(d.stratum,{both:0,leftOnly:1,rightOnly:1,neither:0})
 assert.deepEqual(d.dropRange,[-1,1])
})
test('merging a possible shared cohort is a sensitivity analysis',()=>{
 const deps=[{from:'M1',to:'R1',type:'possible reuse',basis:'hypothetical stress test only'}]
 const c=pairedRows(x,y,caseGraph(cases,deps))
 assert.equal(c.groupCount,1)
 assert.equal(c.dropRange,null)
 assert.equal(c.groupChange,.5)
 assert.equal(c.stratum.neither,1)
 assert.equal(pairedRows(x,y,caseGraph(cases,deps,'recorded')).groupCount,2)
})
test('missing and wrong benchmark pairings fail explicitly',()=>{
 assert.throws(()=>pairedRows(x,y.slice(1),g))
 assert.throws(()=>pairedRows(x,y.map(x=>({...x,expected:'different'})),g))
 assert.throws(()=>pairedRows(x,y,caseGraph(cases.slice(1))))
 assert.throws(()=>pairedRows(x,y,g,'other'))
})
test('one blank answer versus a template leaves all groups in the denominator',()=>{
 const model=prepare(cases,keys)
 const empty=responseTemplate(model.packet)
 const r=structuredClone(empty)
 const key=model.key[0]
 r.answers=[{id:key.publicId,answer:key.answer,evidence:[],reason:'fixture'}]
 const d=paired(model,empty,r,g)
 assert.equal(d.deltaCoverage,1/18)
 assert.equal(d.classifications.n,18)
 assert.equal(d.classifications.groupCount,3)
 assert.equal(d.classifications.claimChange,1/18)
 assert.equal(d.grounded.claimChange,0)
 assert.equal(d.grounded.completeGroupChange,0)
})
test('cost sensitivities use separate bins and one explicit error increment',()=>{
 const policy={perMissing:3,perError:5,perUnsupported:7,perUnsupportedPositive:11}
 const route={id:'route',setupSeconds:2,reviewSeconds:13,
    scores:{n:10,answered:9,correct:7,anchored:4,supportErrors:1}}
 const {outcomes:[s]}=budget([route],policy)
 assert.deepEqual(s.parts,{missing:3,errors:10,citation:21,falseSupportIncrement:11})
 assert.equal(s.total,60)
 assert.throws(()=>budget([route],{...policy,perError:-1}))
 assert.throws(()=>budget([route,{...route,id:'other',scores:{...route.scores,n:11}}],policy))
 assert.throws(()=>budget([{...route,scores:{...route.scores,supportErrors:3}}],policy))
})

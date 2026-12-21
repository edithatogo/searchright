// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {parse} from '../lib/csv.mjs'
import {validateCard,describe,tables,readCards,load} from '../lib/study.mjs'
test('first four questions represent 16 labelled families including pooled-only groups',()=>{
 const study=readCards(),methods=study.cases.filter(c=>c.id.startsWith('M'))
 assert.equal(methods.length,4)
 assert.equal(methods.flatMap(c=>c.families).length,16)
 assert.equal(methods[0].documentCount,5)
 assert.equal(methods[0].families.length,3)
 assert.equal(methods[3].pooled,1)
 assert.ok(study.missingOriginal.includes('CRIT'))
 assert.ok(study.missingOriginal.includes('MINT-PILOT'))
})
test('every exported fact joins to an existing report, preserving URLs and raw text',()=>{
 const study=readCards()
 const files=tables(study)
 const facts=parse(files['evidence.csv']).records
 const report=new Map(study.cases.flatMap(x=>x.records.map(r=>[r.id,r])))
 assert.equal(facts.length,report.size)
 for(const row of facts){
   const orig=report.get(row.id)
   assert.equal(row.url,orig.url)
   assert.equal(row.finding,orig.finding)
   assert.ok(row.id.startsWith(row.question+'-'))
 }
 assert.equal(parse(files['families.csv']).records.length,study.families)
})
test('case text stays anchored to the planned question and order',()=>{
 const c=load('research/M5.json'),plan=new Map(load('timing/plan.json').questions)
 assert.equal(validateCard(c,plan),c)
 assert.throws(()=>validateCard({...c,question:'easier question'},plan))
 assert.throws(()=>validateCard({...c,records:c.records.toReversed()},plan))
 assert.throws(()=>validateCard({...c,rival:''},plan))
})
test('a new report on an earlier trial is flagged across question boundaries',()=>{
 const a=load('research/M5.json'),b=load('research/M6.json')
 b.records[0].groups.push('PARTNER3')
 const r=describe([a,b])
 assert.equal(r.crossQuestionLinks.length,1)
 assert.ok(r.crossQuestionLinks[0].members.includes('M5-2'))
})

// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {indexBy,json} from '../lib/core.mjs'
import {bounds} from '../lib/cohorts.mjs'
import {matrix} from '../lib/estimands.mjs'
import {asOf} from '../lib/decisions.mjs'
const load=k=>json(new URL('../examples/'+k+'.json',import.meta.url))
const refs=indexBy(['M1','R1','A1'].flatMap(k=>json(new URL('../research/'+k+'.json',import.meta.url)).sources))
test('mitral-repair endpoint reconstruction is required even at two years',()=>{
 const profiles=load('mitral')
 assert.ok(profiles.every(p=>refs.has(p.source)))
 const {comparisons}=matrix(profiles)
 assert.equal(comparisons.filter(x=>x.decision==='dependent').length,2)
 assert.equal(comparisons.filter(x=>x.decision==='reconstruct').length,8)
 const two=comparisons.find(x=>x.left==='COAPT'&&x.right==='MITRA-FR-long')
 assert.ok(two.differences.includes('counting')&&!two.differences.includes('horizon'))
})
test('historical source and dose assumptions remain separate',()=>{
 for(const [k,range] of [['treated',[33,70]],['separate',[70,70]],['control',[23,39]]]){
   const model=load('sma-'+k)
   for(const x of [...model.reports,...model.links])assert.ok(refs.has(x.source))
   assert.deepEqual(bounds(model).range,range)
 }
})
test('an announced coordination measure cannot be treated as a country date',()=>{
 const x=load('ohpc'),us=x[0].scope,eu=x.at(-1).scope
 assert.ok(x.every(e=>[...refs.values()].some(r=>r.url===e.url&&r.locator===e.locator)))
 const recorded='2025-12-31'
 assert.equal(asOf(x,us,'2023-04-05',recorded).conclusion,'authorised')
 assert.equal(asOf(x,us,'2023-04-06',recorded).conclusion,'withdrawn')
 assert.equal(asOf(x,us,'2023-04-06').conclusion,'unobserved')
 assert.equal(asOf(x,eu,recorded).conclusion,'unobserved')
 assert.equal(asOf(x,eu,recorded).advisory.length,3)
})

// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {decision,alignment,auditIntervals,intervalTable} from '../lib/intervals.mjs'
import {readCards,load} from '../lib/study.mjs'
import {parse} from '../lib/csv.mjs'
const cards=readCards().cases,rows=load('data/intervals.json')
const real=rows.find(x=>x.family==='REALITY'),mint=rows.find(x=>x.source==='M8-3')
test('REALITY upper bound clears the margin, MINT is only a counterfactual comparison',()=>{
 const a=decision(real),b=decision(mint)
 assert.equal(a.relation,'one-sided only')
 assert.equal(a.boundary.intervalBelowMargin,true)
 assert.equal(b.relation,'includes null')
 assert.equal(b.boundary.intervalBelowMargin,false)
 assert.equal(b.boundary.permitted,'sensitivity only')
 assert.equal(decision({...real,upper:1.25}).boundary.intervalBelowMargin,false)
 assert.equal(decision({...mint,margin:1.40}).boundary.permitted,'sensitivity only')
})
test('Bayesian estimates and one-sided bounds retain their original semantics',()=>{
 const e=rows.find(r=>r.family==='EVOLUT')
 assert.match(decision(e).relation,/posterior/)
 assert.throws(()=>decision({...e,marginBasis:'illustrative',margin:5}))
 assert.throws(()=>decision({...real,lower:0}))
 assert.throws(()=>decision({...real,margin:.99}))
 assert.throws(()=>decision({...real,estimate:1.3}))
 assert.throws(()=>decision({...mint,lower:-1}))
})
test('same trial, different outcomes and crossing studies all remain visible',()=>{
 const a=auditIntervals(rows,cards)
 assert.equal(a.comparisons.length,45)
 const linked=a.comparisons.filter(x=>x.shared)
 assert.equal(linked.length,1)
 assert.deepEqual(linked[0].different,['outcome','horizon','measure'])
 assert.ok(a.comparisons.every(x=>!x.eligible))
 assert.equal(parse(intervalTable(a)).records.length,10)
 assert.equal(alignment(mint,{...mint,id:'alt',family:'new'}).eligible,true)
 assert.throws(()=>auditIntervals([{...real,family:mint.family}],cards))
})

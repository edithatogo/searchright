// SPDX-License-Identifier: Apache-2.0
// Arithmetic agreement is not a test of Kaplan–Meier estimation.
import assert from 'node:assert/strict'
import {readFileSync as read} from 'node:fs'
import {ratePairs} from './match.mjs'
export function explain(raw,methods){
 const pairs=ratePairs(raw)
 assert.equal(pairs.length,methods.length,'Every rate needs a method')
 return pairs.map(({pct,num,den,agrees},i)=>{
   const {method,source,count,total}=methods[i]
   assert.ok(['time-to-event','crude','unknown'].includes(method))
   assert.ok(typeof source==='string'&&source.trim().length)
   assert.ok(num<=den&&den>0&&pct<=100)
   assert.equal(count,num)
   assert.equal(total,den)
   const difference=pct-100*num/den
   const action=method==='time-to-event'?'verify survival estimator separately':
     method==='unknown'?'identify estimator':agrees?'rounded proportion agrees':'investigate arithmetic'
   return {method,source,pct,num,den,action,crudePercent:100*num/den,difference,
     needsEstimatorCheck:method!=='crude',arithmeticDisagreement:method==='crude'&&!agrees}
 })
}
if(import.meta.main){
 const input=JSON.parse(read(new URL('data/M.estimators.json',import.meta.url)))
 const body=read(new URL('data/M.txt',import.meta.url),'utf8').split('\n')[0]
 console.log(JSON.stringify(explain(body,input),null,2))
}

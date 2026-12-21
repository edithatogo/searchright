// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'

// Find the largest set of rows without any declared cohort reuse.
// Connected components alone can over-collapse pooled comparisons.
export function reuse({rows}){
 assert.ok(Array.isArray(rows)&&rows.length&&rows.length<=24,'Expected 1 to 24 candidate rows')
 const seen=new Set()
 for(const {id,cohorts} of rows){
   assert.ok(typeof id==='string'&&id.trim()&&!seen.has(id),'Unique id required')
   seen.add(id)
   assert.ok(Array.isArray(cohorts)&&cohorts.length&&cohorts.every(c=>typeof c==='string'&&c.trim()===c&&c),'Missing cohort')
   assert.equal(cohorts.length,new Set(cohorts).size)
 }
 const block=rows.map((_,i)=>1<<i)
 const pairs=[]
 for(let i=0;i<rows.length;i++)for(let j=0;j<i;j++){
   const shared=rows[i].cohorts.filter(c=>rows[j].cohorts.includes(c))
   if(shared.length){
     pairs.push({left:rows[j].id,right:rows[i].id,shared})
     block[i]|=1<<j
     block[j]|=1<<i
   }
 }
 // Branch on one row. Preserve alternative optima without enumerating all sets.
 const cache=new Map([[0,{size:0,ways:1,example:[],always:0,some:0}]])
 function solve(mask){
   if(cache.has(mask))return cache.get(mask)
   const i=31-Math.clz32(mask),bit=1<<i
   const rest=solve(mask&~block[i])
   const withRow={size:rest.size+1,ways:rest.ways,example:[...rest.example,rows[i].id],
     always:rest.always|bit,some:rest.some|bit}
   const skip=solve(mask^bit)
   const best=withRow.size===skip.size?{...skip,ways:withRow.ways+skip.ways,
      always:withRow.always&skip.always,some:withRow.some|skip.some}:
      withRow.size>skip.size?withRow:skip
   cache.set(mask,best)
   return best
 }
 const best=solve((1<<rows.length)-1)
 const list=mask=>rows.filter((_,i)=>mask&(1<<i)).map(r=>r.id)
 return {rows:rows.length,pairs,maxDisjoint:best.size,example:best.example,optimalSets:best.ways,
   inAllLargestSets:list(best.always),inNoLargestSet:list(~best.some),
   limit:'Declared cohort IDs only. Different IDs can conceal participants in common. Maximum size says nothing about study quality, compatibility or statistical independence.'}
}

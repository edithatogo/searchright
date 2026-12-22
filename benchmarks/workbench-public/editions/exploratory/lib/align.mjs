// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'

const tags=['population','comparison','endpoint','time','analysis','metric','direction']
const valid=s=>typeof s==='string'&&s.length>0&&s.trim()===s
function inspect(row){
 assert.ok(valid(row.id)&&valid(row.source))
 for(const k of tags) assert.ok(row[k]===null||valid(row[k]),'Specify '+k+' or null')
 assert.ok(Array.isArray(row.cohorts)&&row.cohorts.length&&row.cohorts.every(valid))
 assert.ok(['difference','HR','RR'].includes(row.metric))
 assert.ok(['higher favours treatment','lower favours treatment'].includes(row.direction))
 assert.ok(Number.isFinite(row.value))
 const neutral=row.metric==='difference'?0:1
 if(row.interval!==null){
   assert.ok(Array.isArray(row.interval)&&row.interval.length===2&&row.interval.every(Number.isFinite))
   const [l,h]=row.interval
   assert.ok(l<=row.value&&row.value<=h,'Estimate outside interval')
   if(neutral)assert.ok(l>0,'Non-positive interval')
 }
 if(neutral)assert.ok(row.value>0)
 const sign=Math.sign(row.value-neutral)*(row.direction.startsWith('higher')?1:-1)
 return {favours:sign===0?'neither':sign>0?'treatment':'comparator',
   containsNull:row.interval===null?null:row.interval[0]<=neutral&&neutral<=row.interval[1]}
}
export function align({rows,pairs}){
 const byId=new Map(rows.map(r=>[r.id,r]))
 assert.equal(rows.length,byId.size)
 const effect=new Map(rows.map(r=>[r.id,inspect(r)]))
 return pairs.map(pair=>{
   assert.ok(Array.isArray(pair)&&pair.length===2&&pair[0]!==pair[1])
   const [a,b]=pair.map(id=>byId.get(id))
   assert.ok(a&&b,'Unknown row')
   const unknown=tags.filter(k=>a[k]===null||b[k]===null)
   const differences=tags.filter(k=>!unknown.includes(k)&&a[k]!==b[k])
   const shared=a.cohorts.filter(c=>b.cohorts.includes(c))
   const [first,second]=pair.map(id=>effect.get(id))
   const flags=[]
   if(unknown.length)flags.push('unresolved fields')
   if(differences.length)flags.push('different questions')
   if(shared.length)flags.push('common provenance')
   if(!flags.length)flags.push('review aligned estimates')
   const opposing=new Set([first.favours,second.favours])
   return {pair,differences,unknown,shared,first,second,flags,
     oppositePointDirections:opposing.has('treatment')&&opposing.has('comparator'),
     caution:'Direction and interval inclusion are descriptive. Test the contrast directly with design and covariance information before inferring a conflict.'}
 })
}

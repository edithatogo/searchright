// SPDX-License-Identifier: Apache-2.0
import {array,distinct,integer,label,requireThat,ordered,sha} from './core.mjs'
import {contamination} from './dependencies.mjs'

function distribution(g,ids){
 const rows=ids.map(id=>g.idx.get(id))
 const count=key=>Object.fromEntries(ordered(rows.map(r=>r[key]).filter(Boolean))
   .map(k=>[k,rows.filter(r=>r[key]===k).length]))
 return {n:rows.length,projects:count('project'),editions:count('edition'),
   groups:new Set(ids.map(id=>g.lookup.get(id).key)).size}
}

// Size-first greedy placement; tie-breaking uses a seed, never an outcome.
// One connected component is the indivisible allocation unit.
export function folds(g,{n=5,seed='public-review-v3',hold=[]}={}){
 integer(n,'fold count',2)
 requireThat(n<=100,'Too many folds')
 label(seed,'seed')
 const excluded=distinct(array(hold,'excluded records'),'excluded id')
 const blocked=new Set()
 for(const id of excluded){
   requireThat(g.lookup.has(id),'Unrecognised exclusion '+id)
   blocked.add(g.lookup.get(id).key)
 }
 const groups=g.groups.filter(x=>!blocked.has(x.key))
 requireThat(groups.length>=n,'Fewer available components than folds')
 const key=x=>sha(seed+'|'+x.key)
 groups.sort((a,b)=>b.members.length-a.members.length||key(a).localeCompare(key(b),'en'))
 const parts=Array.from({length:n},(_,i)=>({index:i,ids:[],counts:new Map()}))
 const counts=new Map()
 for(const row of groups.flatMap(x=>x.members.map(k=>g.idx.get(k)))){
    counts.set(row.project,(counts.get(row.project)??0)+1)
 }
 const total=[...counts.values()].reduce((a,b)=>a+b,0)
 for(const c of groups){
   const increments=new Map()
   for(const id of c.members){
     const project=g.idx.get(id).project
     increments.set(project,1+(increments.get(project)??0))
   }
   // Incremental cost in the sum of squared fold sizes and project counts.
   function delta(p){
     const expanded=(k,d)=>2*k*d+d*d
     let value=expanded(p.ids.length,c.members.length)/total
     for(const [k,d] of increments)value+=expanded(p.counts.get(k)??0,d)/counts.get(k)
     return value
   }
   const dest=[...parts].sort((a,b)=>delta(a)-delta(b)||a.index-b.index)[0]
   dest.ids.push(...c.members)
   for(const [k,d] of increments)dest.counts.set(k,(dest.counts.get(k)??0)+d)
 }
 const partitions=parts.map(({index,ids})=>({index,ids:ids.sort(),...distribution(g,ids)}))
 const unused=ordered(g.groups.filter(x=>blocked.has(x.key)).flatMap(x=>x.members))
 const result={policy:g.policy,n,seed,hold:ordered(hold),unused,partitions}
 verifyFolds(g,result)
 return result
}

export function verifyFolds(g,plan){
 requireThat(plan.policy===g.policy,'Evaluation policy changed')
 requireThat(plan.partitions.length===integer(plan.n,'folds',2),'Wrong partition count')
 const all=plan.partitions.flatMap(p=>p.ids)
 distinct([...all,...plan.unused],'partition member')
 requireThat(all.length+plan.unused.length===g.idx.size,'Missing benchmark member')
 for(const id of [...all,...plan.unused])requireThat(g.idx.has(id),'Unknown member')
 const required=new Set(plan.hold.flatMap(x=>{
   requireThat(g.lookup.has(x),'Unknown excluded record')
   return g.lookup.get(x).members
 }))
 requireThat(required.size===plan.unused.length&&plan.unused.every(x=>required.has(x)),'Exclusion list is incomplete or too broad')
 for(const [i,p] of plan.partitions.entries()){
   requireThat(p.index===i&&p.ids.length>0,'Invalid partition')
   const outside=all.filter(k=>!p.ids.includes(k))
   const r=contamination(g,[...outside,...plan.unused],p.ids)
   requireThat(r.blocked.length===0,'Split evidence component in fold '+i)
   const expected=distribution(g,p.ids)
   for(const k of Object.keys(expected))requireThat(JSON.stringify(p[k])===JSON.stringify(expected[k]),'Inconsistent fold counts')
 }
 return true
}

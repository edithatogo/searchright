// SPDX-License-Identifier: Apache-2.0
import {array,distinct,indexBy,label,fields,one,ordered,requireThat,sha} from './core.mjs'
import {identity} from './provenance.mjs'

// These types describe why examples must be kept together in a benchmark.
// Transitive blocking is deliberately stronger than pairwise participant overlap.
export const policies={
  document:['document'],
  recorded:['document','historic family','same participants','subset','pooled','shared control'],
  cautious:['document','historic family','same participants','subset','pooled','shared control','possible reuse'],
  topic:['document','historic family','same participants','subset','pooled','shared control','possible reuse','topic']
}

export function validateNodes(nodes){
 const idx=indexBy(array(nodes,'nodes',1))
 for(const x of nodes){
   fields(x,['id','title','project','edition','urls'],['label','notes'])
   label(x.title,'title');label(x.project,'project');label(x.edition,'edition')
   distinct(array(x.urls,'references').map(s=>label(s,'URL')),'source reference')
   for(const u of x.urls)identity(u)
   if(x.label!=null)label(x.label,'answer class')
 }
 return idx
}
function validateEdge(x,idx){
 fields(x,['from','to','type','basis'],['source'])
 for(const key of ['from','to'])requireThat(idx.has(x[key]),'Unknown graph endpoint '+x[key])
 requireThat(x.from!==x.to,'Self-link '+x.from)
 one(x.type,policies.topic,'relationship')
 label(x.basis,'link basis')
 if(x.source!==undefined)identity(x.source)
}
export function sharedDocuments(nodes){
 const byKey=new Map(),edges=[]
 for(const r of nodes){
   for(const key of ordered(r.urls.map(identity))){
     if(!byKey.has(key))byKey.set(key,[])
     byKey.get(key).push(r.id)
   }
 }
 for(const [basis,ids] of byKey){
   const [from,...others]=ordered(ids)
   for(const to of others)edges.push({from,to,type:'document',basis})
 }
 return edges
}

function components(adjacency){
 const groups=[],visited=new Set()
 for(const id of ordered(adjacency.keys())){
   if(visited.has(id))continue
   const q=[id]
   visited.add(id)
   for(let i=0;i<q.length;i++){
     for(const {id:next} of adjacency.get(q[i])){
       if(!visited.has(next)){visited.add(next);q.push(next)}
     }
   }
   groups.push(q.sort())
 }
 return groups
}
export function graph(nodes,links=[],policy='cautious'){
 const allowed=policies[one(policy,Object.keys(policies),'graph policy')]
 const idx=validateNodes(nodes)
 const edges=[...array(links,'edges'),...sharedDocuments(nodes)]
 const adjacency=new Map([...idx.keys()].map(k=>[k,[]]))
 const active=[],excluded=[]
 for(const edge of edges){
   validateEdge(edge,idx)
   if(!allowed.includes(edge.type)){excluded.push(edge);continue}
   active.push(edge)
   const {from,to}=edge
   adjacency.get(from).push({id:to,edge})
   adjacency.get(to).push({id:from,edge})
 }
 for(const values of adjacency.values())
   values.sort((x,y)=>x.id.localeCompare(y.id,'en')||x.edge.type.localeCompare(y.edge.type,'en')||x.edge.basis.localeCompare(y.edge.basis,'en'))
 const lookup=new Map()
 const groups=components(adjacency).map(members=>{
   const rows=members.map(k=>idx.get(k))
   const group={key:sha(JSON.stringify(members)),members,projects:ordered(rows.map(x=>x.project)),
     editions:ordered(rows.map(x=>x.edition)),documents:ordered(rows.flatMap(x=>x.urls.map(identity)))}
   for(const id of members)lookup.set(id,group)
   return group
 })
 function explain(a,b){
   requireThat(idx.has(a)&&idx.has(b),'Unknown graph key')
   if(lookup.get(a)!==lookup.get(b))return null
   const prev=new Map([[a,null]]),q=[a]
   for(let i=0;i<q.length&&!prev.has(b);i++){
     for(const {id,edge} of adjacency.get(q[i])){
       if(prev.has(id))continue
       prev.set(id,{from:q[i],to:id,reason:edge})
       q.push(id)
     }
   }
   const path=[]
   for(let cur=b;cur!==a;cur=prev.get(cur).from)path.push(prev.get(cur))
   return path.reverse()
 }
 return {policy,idx,active,excluded,groups,lookup,explain}
}

export function contamination(g,fit,test){
 const trained=new Set(distinct(array(fit,'training ids'),'training id'))
 const held=new Set(distinct(array(test,'test ids'),'test id'))
 for(const id of [...trained,...held])requireThat(g.idx.has(id),'Unknown partition key '+id)
 const leaks=[]
 for(const {key,members} of g.groups){
   const left=members.filter(x=>trained.has(x)),right=members.filter(x=>held.has(x))
   if(left.length&&right.length)leaks.push({key,trained:left,tested:right,path:g.explain(left[0],right[0])})
 }
 const blocked=ordered(leaks.flatMap(r=>r.tested))
 return {policy:g.policy,training:trained.size,test:held.size,leaks,blocked,
   candidates:ordered([...held].filter(k=>!blocked.includes(k))),
   warning:'Unlinked cases may still share data. A common document or transitive path blocks splitting without implying that every pair shares participants.'}
}

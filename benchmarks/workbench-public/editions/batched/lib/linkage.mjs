// SPDX-License-Identifier: Apache-2.0
import {array,distinct,fields,indexBy,label,ordered,one,requireThat} from './core.mjs'

// A source is an evidence locator. A trial family is a curated linkage.
// A shared family means the reports cannot count as independent replication.
// Separate labels cannot certify disjoint participants.
export function documentID(url){
 const u=new URL(label(url))
 requireThat(u.protocol==='https:'&&!u.username&&!u.password&&!u.port&&!/\s/.test(url),'Expected an uncredentialled HTTPS URL')
 const {hostname:h,pathname:p}=u
 if(h==='pubmed.ncbi.nlm.nih.gov'&&/^\/[1-9]\d*\/?$/.test(p))return 'PMID:'+p.split('/')[1]
 if(h==='pmc.ncbi.nlm.nih.gov'&&/^\/articles\/PMC\d+\/?$/.test(p))return p.split('/')[2]
 if(h==='doi.org'&&/^\/10\.\d+\//.test(p))return 'DOI:'+p.slice(1).toLowerCase()
 if(h==='clinicaltrials.gov'&&/^\/study\/NCT\d{8}\/?$/.test(p))return p.split('/')[2]
 u.hash=''
 for(const k of [...u.searchParams.keys()])if(k.startsWith('utm_'))u.searchParams.delete(k)
 u.searchParams.sort()
 return u.href
}
export function seenIndex(rows){
 const map=new Map()
 for(const [id,urls] of rows){
   for(const url of urls){
     const key=documentID(url)
     if(!map.has(key))map.set(key,new Set())
     map.get(key).add(id)
   }
 }
 return map
}
export function linkReports(reports,prior=new Map()){
 const byID=indexBy(array(reports,'reports',1))
 const families=new Map(),documents=new Map()
 const records=[]
 function add(map,k,id){
   if(!map.has(k))map.set(k,[])
   map.get(k).push(id)
 }
 for(const row of reports){
   fields(row,['id','url','locator','finding','role','groups'])
   for(const s of [row.locator,row.finding])label(s)
   const role=one(row.role,['trial','extension','analysis','pool','observational','document'])
   const groups=distinct(array(row.groups,'groups',role==='document'?0:1))
   requireThat(role!=='pool'||groups.length>=2,'A pool needs at least two family IDs')
   requireThat(role!=='document'||groups.length===0,'A document cannot add trial families')
   for(const id of groups)add(families,label(id),row.id)
   const doc=documentID(row.url)
   add(documents,doc,row.id)
   records.push({...row,doc,prior:ordered(prior.get(doc)??[])})
 }
 const repeatedKeys=map=>[...map].filter(([,ids])=>ids.length>1).map(([key,ids])=>({key,ids:ordered(ids)}))
 const trialLinks=ordered(families.keys()).map(key=>{
   const reports=ordered(families.get(key))
   const originals=reports.filter(id=>['trial','observational'].includes(byID.get(id).role))
   return {group:key,reports,originals,repeated:reports.length>1,hasOriginal:originals.length>0}
 })
 return {records,trialLinks,repeatedDocuments:repeatedKeys(documents),documents:documents.size,
   priorHits:records.filter(x=>x.prior.length).length}
}

// Connected components for evaluation splits. A pooled report can bridge
// two genuine trials, so component counts are never labelled as trial counts.
export function evaluateSplit(records,train=[],test=[]){
 const ids=indexBy(records)
 const adjacency=new Map(records.map(x=>[x.id,[]]))
 const first=new Map()
 for(const r of records){
   const tokens=['document:'+documentID(r.url),...r.groups.map(id=>'family:'+id)]
   for(const reason of tokens){
     if(!first.has(reason)){first.set(reason,r.id);continue}
     const a=first.get(reason)
     adjacency.get(a).push([r.id,reason]);adjacency.get(r.id).push([a,reason])
   }
 }
 for(const id of distinct([...train,...test]))requireThat(ids.has(id),'Unknown or repeated split member '+id)
 const seen=new Set(),components=[]
 for(const id of ordered(ids.keys())){
   if(seen.has(id))continue
   const queue=[id],links=[]
   seen.add(id)
   for(const k of queue){
     for(const [v,why] of adjacency.get(k)){
       if(seen.has(v))continue
       seen.add(v);queue.push(v);links.push({from:k,to:v,why})
     }
   }
   const members=ordered(queue)
   const left=members.filter(i=>train.includes(i)),right=members.filter(i=>test.includes(i))
   components.push({members,links,train:left,test:right,leak:Boolean(left.length&&right.length)})
 }
 return {components,blocked:components.filter(x=>x.leak).length,
   scope:'Recorded document and population links only. Unobserved overlap remains possible.'}
}

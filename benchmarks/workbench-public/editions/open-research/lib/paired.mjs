// SPDX-License-Identifier: Apache-2.0
import {ordered,requireThat,indexBy,array,integer,label,one} from './core.mjs'
import {evaluate} from './benchmark.mjs'
import {graph} from './dependencies.mjs'

// Source groups, not claims, are the resampling units. Do not interpret
// leave-one-out ranges as confidence or prediction intervals.
export function caseGraph(cases,edges=[],policy='cautious'){
 const nodes=cases.map(c=>({id:c.id,title:c.title,project:c.id[0],edition:'benchmark',urls:ordered(c.sources.map(s=>s.url))}))
 return graph(nodes,edges,policy)
}
export function pairedRows(left,right,g,metric='anchored'){
 one(metric,['correct','anchored'],'metric')
 const a=indexBy(array(left,'left rows',1)),b=indexBy(array(right,'right rows',1))
 requireThat(a.size===b.size,'Paired row counts differ')
 const groups=new Map()
 for(const [id,l] of a){
   const r=b.get(id)
   requireThat(r&&l.expected===r.expected&&l.case===r.case,'Different questions or reference '+id)
   requireThat(typeof l[metric]==='boolean'&&typeof r[metric]==='boolean','Non-boolean score')
   const c=g.lookup.get(l.case)
   requireThat(c,'Missing case graph key '+l.case)
   if(!groups.has(c.key))groups.set(c.key,{key:c.key,cases:c.members,questions:[],left:0,right:0})
   const bucket=groups.get(c.key)
   bucket.questions.push(id)
   bucket.left+=Number(l[metric]);bucket.right+=Number(r[metric])
 }
 const records=[...groups.values()].sort((x,y)=>x.key.localeCompare(y.key,'en')).map(x=>{
   const n=x.questions.length
   return {...x,questions:x.questions.sort(),n,delta:(x.right-x.left)/n,bothPerfect:x.left===n&&x.right===n,
     leftPerfect:x.left===n,rightPerfect:x.right===n}
 })
 const total=records.length
 const groupSum=records.reduce((s,x)=>s+x.delta,0)
 const claimChange=records.reduce((s,x)=>s+x.right-x.left,0)/a.size
 const groupChange=groupSum/total
 const drop=records.map(x=>({exclude:x.cases,change:total>1?(groupSum-x.delta)/(total-1):null}))
 const stratum={both:0,leftOnly:0,rightOnly:0,neither:0}
 for(const x of records)stratum[x.leftPerfect?(x.rightPerfect?'both':'leftOnly'):(x.rightPerfect?'rightOnly':'neither')]++
 return {metric,policy:g.policy,groupCount:total,n:a.size,claimChange,groupChange,
  completeGroupChange:(stratum.rightOnly-stratum.leftOnly)/total,stratum,records,drop,
  dropRange:total>1?[Math.min(...drop.map(x=>x.change)),Math.max(...drop.map(x=>x.change))]:null,
  warning:'Differences are right minus left. A group gets equal weight regardless of claim count. A complete group requires every claim. Group membership is a recorded dependence boundary, not evidence of independence.'}
}
export function paired(model,left,right,g){
 const a=evaluate(model,left),b=evaluate(model,right)
 const result={fingerprint:model.packet.fingerprint,deltaCoverage:b.all.coverage-a.all.coverage,
    classifications:pairedRows(a.rows,b.rows,g,'correct'),grounded:pairedRows(a.rows,b.rows,g,'anchored')}
 return result
}

// Review costs supplied explicitly by the caller, expressed on one time scale.
// An extra citation is a review requirement, not an automatic improvement.
export function budget(frontier,policy){
 const rows=indexBy(array(frontier,'routes',1),'routes')
 const variables=['perMissing','perError','perUnsupported','perUnsupportedPositive']
 for(const k of variables)integer(policy[k],k)
 const outcomes=[]
 for(const route of rows.values()){
   label(route.id,'route')
   integer(route.setupSeconds,'setup')
   integer(route.reviewSeconds,'review')
   const s=route.scores
   for(const k of ['n','answered','correct','anchored','supportErrors'])integer(s[k],k)
   requireThat(s.answered<=s.n&&s.correct<=s.answered&&s.anchored<=s.correct&&s.supportErrors<=s.answered-s.correct,'Impossible score counts')
   const parts={missing:(s.n-s.answered)*policy.perMissing,
     errors:(s.answered-s.correct)*policy.perError,
     citation:(s.correct-s.anchored)*policy.perUnsupported,
     falseSupportIncrement:s.supportErrors*policy.perUnsupportedPositive}
   const repair=integer(Object.values(parts).reduce((s,x)=>s+x,0),'repair')
   outcomes.push({id:route.id,n:s.n,parts,repair,total:integer(repair+route.setupSeconds+route.reviewSeconds,'total')})
 }
 requireThat(ordered(outcomes.map(x=>x.n)).length===1,'Different task volumes')
 return {outcomes,policy,note:'Scenario only. Supply disjoint time components. Do not add modelled repair costs to measured totals that already include repair.'}
}

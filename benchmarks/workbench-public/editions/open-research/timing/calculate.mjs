// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {fileURLToPath} from 'node:url'
import {resolve} from 'node:path'
import {encode,json} from '../lib/core.mjs'
import {csv} from '../lib/csv.mjs'
export function compute(log){
 const t=s=>{
   const v=Date.parse(log.date+'T'+s+'Z')
   assert.ok(Number.isSafeInteger(v),'Missing or invalid timestamp '+s)
   return v
 }
 const sec=ms=>Math.round(ms)/1000
 const jobs=log.jobs
 assert.equal(new Set(jobs.map(j=>j.id)).size,jobs.length)
 assert.equal(new Set(jobs.map(j=>j.url)).size,jobs.length)
 const inner=[],outer=[]
 for(const j of jobs){
   const add=(arr,a,b)=>{
     assert.ok(t(a)<=t(b))
     arr.push({id:j.id,start:t(a),end:t(b)})
   }
   if(j.continued){
     assert.ok(t(j.sent)<=t(j.initialGenerating)&&t(j.initialGenerating)<=t(j.extensionPrompt))
     assert.ok(t(j.extensionPrompt)<=t(j.continued))
     add(outer,j.sent,j.extensionPrompt)
   }
   assert.ok(t(j.continued??j.sent)<=t(j.live)&&t(j.last)<=t(j.done))
   add(inner,j.live,j.last)
   add(outer,j.continued??j.sent,j.done)
 }
 // Treat a job as continuing between observed running polls. No extrapolation
 // from native "worked for" counters. Split the interval before counting to
 // prevent duplicate time when two threads in a project are both active.
 function segments(arr){
   const points=[...new Set(arr.flatMap(r=>[r.start,r.end]))].sort((a,b)=>a-b)
   return points.slice(1).map((end,i)=>{
     const start=points[i]
     const live=arr.filter(r=>r.start<=start&&end<=r.end).map(r=>r.id)
     return {start,end,live,n:live.length,projects:new Set(live.map(x=>x[0])).size}
   })
 }
 const narrow=segments(inner),wide=segments(outer)
 const peak=Math.max(...narrow.map(r=>r.n))
 const span=(a,b,c,d)=>Math.max(0,Math.min(b,d)-Math.max(a,c))
 const gaps=log.gaps.map(([a,b])=>[t(a),t(b)])
 const cut=(a,b)=>gaps.reduce((n,[c,d])=>n+span(a,b,c,d),0)
 const bucket=()=>({wall:0,excluded:0,net:0})
 const totals={},rows=[]
 for(const [i,[from,category,label,exclude]] of log.phases.slice(0,-1).entries()){
   const until=log.phases[i+1][0]
   const start=t(from),end=t(until),wall=end-start
   const excluded=Math.round(1000*exclude),net=wall-excluded,gap=cut(start,end)
   assert.ok(net>=0&&excluded>=gap&&gap>=0,'Invalid phase time '+label)
   const group=totals[category]??=bucket()
   group.wall+=wall;group.excluded+=excluded;group.net+=net
   rows.push({category,from,until,label,wall,net,gap,remainingWait:excluded-gap})
 }
 const elapsed=t(log.phases.at(-1)[0])-t(log.phases[0][0])
 const sum=(rr,key)=>rr.reduce((s,r)=>s+r[key],0)
 assert.equal(sum(rows,'wall'),elapsed)
 assert.equal(sum(rows,'gap'),gaps.reduce((n,[s,e])=>n+e-s,0))
 function overlap(category,condition){
   const rr=rows.filter(r=>r.category===category)
   const values=rr.map(r=>{
     const work=segments=>segments.filter(condition).reduce((s,h)=>{
       const a=Math.max(h.start,t(r.from)),b=Math.min(h.end,t(r.until))
       return b<=a?s:s+b-a-cut(a,b)
     },0)
     // Remaining wait positions in each phase are unknown. Place all of
     // them inside the intersection for the low estimate and outside for high.
     const low=Math.max(0,work(narrow)-r.remainingWait)
     const high=Math.min(r.net,work(wide))
     assert.ok(low<=high)
     return {low,high}
   })
   return [sec(sum(values,'low')),sec(sum(values,'high'))]
 }
 const {I,W,D,V,S,E,X}=totals
 const assisted=W.net+V.net
 const savings=D.net-assisted
 const categorySeconds=Object.fromEntries(Object.entries(totals).map(([k,v])=>[k,{
   wall:sec(v.wall),excludedWithin:sec(v.excluded),activeCredited:['E','X'].includes(k)?0:sec(v.net)
 }]))
 const active=I.net+S.net+D.net+assisted
 assert.equal(active+E.wall+X.wall+sum(rows.filter(r=>!['E','X'].includes(r.category)),'gap')+
    sum(rows.filter(r=>!['E','X'].includes(r.category)),'remainingWait'),elapsed)
 const lastBuild=rows.filter(x=>x.category==='I').at(-1).net
 const summary={
  unit:'seconds',startUTC:log.phases[0][0],endUTC:log.phases.at(-1)[0],elapsed:sec(elapsed),
  activeBothRoutesAndSharedWork:sec(active),categorySeconds,recordedGaps:sec(sum(rows,'gap')),
  paired:{direct:sec(D.net),assisted:sec(assisted),netSaved:sec(savings),
   costRatio:+(assisted/D.net).toFixed(3),breakEvenExtraDirect:sec(-savings),
   directPlusCommon:sec(I.net+S.net+D.net),assistedPlusCommon:sec(I.net+S.net+assisted)},
  sensitivity:{
   beforeComparisonSpecificSoftware:sec(I.net-lastBuild),
   chargeLastBuildToAssistedNetSaved:sec(savings-lastBuild),
   creditUnexplainedDirectGapAsWorkNetSaved:sec(savings+sum(rows.filter(r=>r.category==='D'),'gap')),
   withAllOperationOverheadRemovedNetSaved:sec(D.net-V.net),
   maxOperationsToBreakEvenAtObservedReviewTime:sec(D.net-V.net),
   overheadReductionFractionToBreakEven:+(1-(D.net-V.net)/W.net).toFixed(4),
   zeroVerificationNetSaved:sec(D.net-W.net)
  },
  parallel:{
   questions:jobs.length,peakBetweenRunningPolls:peak,
   peakIntervalsUTC:narrow.filter(r=>r.n===peak).map(r=>({start:new Date(r.start).toISOString(),end:new Date(r.end).toISOString(),jobs:r.live})),
   implementationDuringAnyJob:overlap('I',r=>r.projects>=1),
   implementationDuringAllThreeProjects:overlap('I',r=>r.projects===3),
   implementationDuringAtLeastTwoProjects:overlap('I',r=>r.projects>=2),
   directDuringAnyJob:overlap('D',r=>r.projects>=1),
   observedSpanFirstDispatchToLastRead:sec(Math.max(...jobs.map(j=>t(j.done)))-Math.min(...jobs.map(j=>t(j.sent)))),
   method:'Left estimates count time between running observations under continuity. Right estimates allow dispatch through first observed completion. Overlap is union time. Unobserved stalls can reduce true execution. No server telemetry was used.'
  }
 }
 return {summary,rows}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const {summary,rows}=compute(json(new URL('record.json',import.meta.url)))
 if(process.argv[2]==='phases')process.stdout.write(csv(Object.keys(rows[0]),rows))
 else process.stdout.write(encode(summary))
}

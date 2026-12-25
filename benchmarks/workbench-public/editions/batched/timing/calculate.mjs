// SPDX-License-Identifier: Apache-2.0
import {day,requireThat,encode,sha,distinct} from '../lib/core.mjs'
import {load,base} from '../lib/study.mjs'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'

const sum=xs=>xs.reduce((a,b)=>a+b,0)
const sec=ms=>ms/1000
const nearest=x=>+x.toFixed(3)
const ms=s=>Math.round(s*1000)
const clip=([a,b],[c,d])=>Math.max(0,Math.min(b,d)-Math.max(a,c))
function increasing(ts){
 requireThat(ts.every((t,i)=>Number.isSafeInteger(t)&&(!i||t>=ts[i-1])),'Non-monotone events')
}
function intervals(j,t){
 const start=t(j.sent),observed=t(j.initialLive),lastBefore=t(j.initialLast)
 const pause=t(j.extensionPrompt),resume=t(j.continued),live=t(j.live)
 const last=t(j.last),done=t(j.done)
 increasing([start,observed,lastBefore,pause,resume,live,last,done])
 const inner=[[observed,lastBefore]],outer=[[start,pause]]
 if(j.approval){
   const [seen,clicked,confirmed]=j.approval.slice(0,3).map(t)
   increasing([live,seen,clicked,confirmed,last])
   // No second running check between Skip and the next permission prompt.
   inner.push([confirmed,last])
   outer.push([resume,seen],[clicked,done])
 }else{
   inner.push([live,last])
   outer.push([resume,done])
 }
 return {id:j.id,start,last,done,inner,outer}
}
export function overlap(phase,windows,gaps,threshold){
 const bounds=[phase.a,phase.b]
 const edges=[...new Set([...bounds,...windows.flat(2),...gaps.flat()])].sort((a,b)=>a-b)
 let total=0
 for(let i=1;i<edges.length;i++){
   const part=edges.slice(i-1,i+1)
   if(!clip(bounds,part)||gaps.some(g=>clip(g,part)>0))continue
   if(windows.filter(w=>w.some(interval=>clip(interval,part)>0)).length>=threshold)
     total+=part[1]-part[0]
 }
 return total
}
export function calculate(log,prior){
 const date=day(log.date)
 const t=s=>{
   requireThat(/^(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d\.\d{3}$/.test(s),'Invalid UTC time')
   return Date.parse(date+'T'+s+'Z')
 }
 const p=log.phases
 requireThat(p.at(-1)[1]==='E'&&p.at(-1)[3]===0,'Missing end marker')
 const startUTC=p[0][0],endUTC=p.at(-1)[0]
 const start=t(startUTC),end=t(endUTC)
 const gaps=log.gaps.map(([a,b])=>[t(a),t(b)])
 increasing([start,...gaps.flat(),end])
 const categories=['W','D','V','S','I']
 const phases=p.slice(0,-1).map(([ts,k,desc,excluded],i)=>{
   const a=t(ts),b=t(p[i+1][0]),wall=b-a,skip=ms(excluded)
   const gap=sum(gaps.map(g=>clip([a,b],g)))
   requireThat(categories.includes(k)&&wall>0&&Number.isSafeInteger(skip)&&skip>=gap&&skip<=wall,'Invalid phase '+ts)
   return {a,b,k,desc,wall,skip,wait:skip-gap,active:wall-skip}
 })
 const jobs=log.jobs.map(j=>intervals(j,t))
 requireThat(distinct(jobs.map(j=>j.id)).sort().join('')==='AMR','Require one batch per project')
 jobs.forEach(j=>increasing([start,j.start,j.done,end]))
 const total=(k,f='active')=>sum(phases.filter(p=>p.k===k).map(p=>p[f]))
 const categorySeconds=Object.fromEntries(categories.map(k=>[k,{
   wall:sec(total(k,'wall')),excludedWithin:sec(total(k,'skip')),activeCredited:sec(total(k))}]))
 const [w,d,v,s,i]=categories.map(k=>total(k)),cost=w+v,net=d-cost
 const design=phases.filter(p=>p.k==='D')
 requireThat(design.length===12&&design.at(-1).b<=phases.find(p=>p.k==='V').a,'Need direct-first answers')
 const coverage=(n,kind='I')=>{
   const slots=phases.filter(p=>p.k===kind)
   const low=sum(slots.map(p=>Math.max(0,overlap(p,jobs.map(j=>j.inner),gaps,n)-p.wait)))
   const high=sum(slots.map(p=>Math.min(p.active,overlap(p,jobs.map(j=>j.outer),gaps,n))))
   requireThat(low<=high&&high<=total(kind),'Invalid overlap')
   return [sec(low),sec(high)]
 }
 const first=Math.min(...jobs.map(j=>j.start))
 const lastDispatch=Math.max(...jobs.map(j=>j.start))
 const dispatch=phases.find(p=>p.a<=first&&lastDispatch<p.b)
 requireThat(dispatch?.k==='W','Dispatch must be part of operations')
 const preparation=sum(phases.filter(p=>p.k==='W'&&p.b<=dispatch.a).map(p=>p.active))
 const operations={preparation:sec(preparation),batchDispatch:sec(dispatch.active),
   statusPermissionsAndRecovery:sec(w-preparation-dispatch.active),
   extensionSkips:jobs.length,pubmedApprovals:log.jobs.filter(j=>j.approval).length}
 const earlier=prior.categorySeconds
 const batchCost=ms(earlier.W.activeCredited),oldVerify=ms(earlier.V.activeCredited)
 requireThat(batchCost+oldVerify===ms(prior.paired.assisted),'Earlier total mismatch')
 const inReview=phases.filter(p=>p.k==='I'&&/evidence browser|review completeness/.test(p.desc))
 const rendering=sum(inReview.map(p=>p.active))
 const byProject=Object.fromEntries(jobs.map(j=>[j.id,{
   directSeconds:sec(sum(design.filter(p=>p.desc.startsWith(j.id)).map(p=>p.active))),
   secondsFromSendToLastRunning:sec(j.last-j.start),secondsFromSendToFirstStopped:sec(j.done-j.start)
 }]))
 return {unit:'seconds',date,startUTC,endUTC,elapsed:sec(end-start),categorySeconds,operations,
    activeBothRoutesAndSharedWork:sec(w+d+v+s+i),toolLatency:sec(sum(phases.map(p=>p.wait))),
    estimatedGaps:sec(sum(gaps.map(([a,b])=>b-a))),
    paired:{direct:sec(d),assisted:sec(cost),netSaved:sec(net),percentDirectSaved:nearest(net*100/d),
      directPlusCommon:sec(s+i+d),assistedPlusCommon:sec(s+i+cost),secondsSavedPerQuestion:nearest(sec(net)/12)},
    sensitivity:{
      allCommonDesignToAssistedNetSaved:sec(net-s),
      fractionOfDirectRecheckThatExhaustsSaving:nearest(Math.max(net,0)/d),
      extraCheckingPerQuestionToBreakEven:nearest(sec(net)/12),
      reviewSoftwareAlsoToAssistedNetSaved:sec(net-rendering),
      extraTenSecondsOfCheckingNetSaved:sec(net-10000),
      repeatingDirectSearchInFullForVerificationNetSaved:sec(-cost),
      maxVerificationToBreakEven:sec(d-w),maxOperationsToBreakEven:sec(d-v),
      excludeAllOperationsNetSaved:sec(d-v),
      withSynchronousToolWaitNetSaved:sec(total('D','wall')-total('W','wall')-total('V','wall')),
      note:'Separate alternatives. The full repeat adds D to the observed assisted cost. The software case adds both review interface development phases. The synchronous case measures occupied intervals, excluding time between them.'},
    previous:{threads:12,questions:prior.parallel.questions,operations:sec(batchCost),
      verification:sec(oldVerify),direct:prior.paired.direct,assisted:prior.paired.assisted,netSaved:prior.paired.netSaved,
      fewerOperationsSeconds:sec(batchCost-w),operationsPercentReduction:nearest(100*(batchCost-w)/batchCost),
      verificationChange:sec(v-oldVerify),directChange:sec(d-ms(prior.paired.direct)),
      changeInNetSaved:sec(net-ms(prior.paired.netSaved)),interpretation:'Different questions and work sessions. These differences cannot isolate a batching effect.'},
    parallel:{threads:jobs.length,questions:design.length,byProject,
      firstDispatchToFinalStopWindow:[sec(Math.max(...jobs.map(j=>j.last))-first),sec(Math.max(...jobs.map(j=>j.done))-first)],
      implementationDuringAnyJob:coverage(1),implementationDuringAtLeastTwoProjects:coverage(2),implementationDuringAllThreeProjects:coverage(3),
      directControlDuringAnyJob:coverage(1,'D'),
      assumption:'Running between observed live markers, excluding known prompts. Wider intervals extend to the next observed pause or stop. A single live observation has zero inner width. Unknown stalls remain possible. Count each millisecond once.'},
    method:'Net assistant active-time proxy equals D minus W and V. Shared work cancels. All checking, corrections, recovery in the field and link tests are included. End at the last review check. Later experimental analysis and package integrity checks are excluded. The direct review supplied the verification reference. The same assistant performed both routes. Independent verification from scratch may take longer.'}
}
export function replay(){
 const log=load('timing/record.json')
 requireThat(encode(log.jobs)===encode(load('timing/jobs.json')),'Thread log mismatch')
 const expected=load('data/seen.json').inputs.find(x=>x.file==='timing/results.json')
 requireThat(sha(readFileSync(join(base,'timing/previous.json')))===expected.sha256,'Earlier timing changed')
 return calculate(log,load('timing/previous.json'))
}
if(import.meta.main)process.stdout.write(encode(replay()))

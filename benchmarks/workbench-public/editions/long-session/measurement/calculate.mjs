// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const data=JSON.parse(readFileSync(new URL('activity.json',import.meta.url)))
const time=t=>Date.parse(data.dateUTC+'T'+t+'Z')-Date.parse(data.dateUTC+'T00:00:00Z')
const round=x=>Math.round(x*1000)/1000
const sum=a=>a.reduce((s,x)=>s+x,0)
const calls=data.timedCalls.map(([a,b])=>[time(a),time(b)])
const runs=data.turns.map(([id,...rest])=>[id,...rest.map(time)])
assert.equal(new Set(runs.map(r=>r[0])).size,15)
for(const [,s,a,b,c] of runs)assert(s<=a&&a<=b&&b<=c)
for(let i=1;i<calls.length;i++)assert(calls[i][0]>=calls[i-1][1])
const within=(a,b)=>sum(calls.map(([x,y])=>Math.max(0,Math.min(y,b)-Math.max(x,a))))
const totals={},timeline=[]
const phases=data.phases.slice(0,-1).map(([utc,label],i)=>{
  const type=label[0],a=time(utc),b=time(data.phases[i+1][0])
  const wall=(b-a)/1000,wait=within(a,b)/1000+sum(data.browserWaitSeconds[utc]??[])
  assert(wall>=wait&&wall>0)
  const active=type==='E'?0:wall-wait
  const bucket=totals[type]??={wall:0,wait:0,active:0}
  bucket.wall+=wall;bucket.wait+=wait;bucket.active+=active
  timeline.push({utc,label,wall,wait,active})
  return {a,b,type}
})
// Split at every boundary. Count an interval only once regardless of concurrent jobs.
function overlap(end){
  let out=[0,0,0,0]
  for(const {type,a,b} of phases){
    if(type!=='I')continue
    const cuts=[...new Set([a,b,...runs.flatMap(r=>[r[2],r[end]]).filter(v=>a<v&&v<b)])].sort((x,y)=>x-y)
    for(let i=1;i<cuts.length;i++){
      const x=cuts[i-1],y=cuts[i]
      const k=new Set(runs.filter(r=>r[2]<=x&&r[end]>=y).map(r=>r[0][0])).size
      out[k]+=(y-x-within(x,y))/1000
    }
  }
  assert(Math.abs(sum(out)-totals.I.active)<0.001)
  return {any:sum(out.slice(1)),allThree:out[3],secondsByConcurrentProjectCount:out}
}
const reviewStart=time(data.phases.find(x=>x[1].startsWith('W:read responses'))[0])
const split=boundary=>sum(timeline.filter(x=>x.label.startsWith('W:')&&time(x.utc)<boundary).map(x=>x.active))
const {D,I,W,S,E}=totals
const common=S.active+I.active
const setup=split(phases.find(p=>p.type==='I').a),pre=split(reviewStart)
const d=common+D.active,w=common+W.active
const metrics={
 units:'seconds',stopUTC:data.phases.at(-1)[0],experimentWall:(phases.at(-1).b-phases[0].a)/1000,
 totals,WBsetup:setup,coordination:pre-setup,answerCheck:W.active-pre,
 implementationOverlap:{toLastGenerating:overlap(3),toFirstObservedComplete:overlap(4)},
 latestFinishFromFirstDispatch:[3,4].map(k=>(Math.max(...runs.map(r=>r[k]))-Math.min(...runs.map(r=>r[1])))/1000),
 directActiveWithCommon:d,assistedActiveWithCommon:w,activeSecondsSaved:d-w,
 activeSecondsSavedIfSetupFree:d-w+setup,
 activeSecondsSavedIfAllIntermediateCoordinationFree:d-w+(pre-setup),
 wallDeltaExcludingBackgroundWait:D.wall-W.wall,
 directWallWithCommon:I.wall+S.wall+D.wall,
 assistedWallFloor:I.wall+S.wall+W.wall,
 assistedWallIfAllDirectPhasesBecomeIdle:I.wall+S.wall+W.wall+D.wall,
 experimentElapsedBeforeRecoveryExclusion:S.wall+D.wall+W.wall+I.wall+E.wall,
 timeline
}
assert(Math.abs(metrics.experimentWall-metrics.experimentElapsedBeforeRecoveryExclusion)<0.001)
console.log(JSON.stringify(metrics,(k,v)=>typeof v==='number'?round(v):v,2))

// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
const get=file=>JSON.parse(readFileSync(new URL(file,import.meta.url)))
const sum=arr=>arr.reduce((a,b)=>a+b,0)
const time=t=>{
 assert.match(t,/^(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d\.\d{3}$/)
 return Date.parse('2000-01-01T'+t+'Z')
}
const seconds=n=>n/1000
const round=x=>+x.toFixed(3)
const ms=n=>Math.round(n*1000)
const ascending=x=>x.forEach((v,i)=>{if(i)assert.ok(v>=x[i-1],'Out-of-order observations')})
function windows(job){
 const a=time(job.sent),events=job.events.map(([ts])=>time(ts))
 assert.equal(job.events.at(-1)[1],'response')
 assert.ok(job.events.length>1&&job.events.slice(0,-1).every(x=>x[1]==='running'))
 ascending([a,...events])
 return {a,first:events[0],last:events.at(-2),stop:events.at(-1)}
}
function intersect(p,windows,min,inner){
 const bounds=windows.map(j=>inner?[j.first,j.last]:[j.a,j.stop])
 const ends=[...new Set([p.a,p.b,...bounds.flat()])].sort((x,y)=>x-y)
 let total=0
 for(let i=1;i<ends.length;i++){
   const l=ends[i-1],r=ends[i]
   if(l<p.a||r>p.b)continue
   if(bounds.filter(([a,b])=>l>=a&&r<=b).length>=min)total+=r-l
 }
 return inner?Math.max(0,total-p.wait):Math.min(total,p.active)
}
export function calculate(log,previous,novelty){
 const p=log.phases
 assert.equal(p.at(-1)[1],'E')
 assert.equal(log.gaps.length,0,'Unmodelled interruptions')
 const rows=p.slice(0,-1).map(([ts,k,desc,w],i)=>{
  const a=time(ts),b=time(p[i+1][0]),wall=b-a,wait=ms(w)
  assert.ok(wall>0&&wait>=0&&wait<=wall&&['W','V','D','C','I','S'].includes(k),'Invalid interval')
  return {a,b,k,desc,wall,wait,active:wall-wait}
 })
 const inCategory=k=>rows.filter(r=>r.k===k)
 const subtotal=(rs,f='active')=>sum(rs.map(x=>x[f]))
 const keys=['W','V','D','C','I','S']
 const [W,V,D,C,I,S]=keys.map(k=>subtotal(inCategory(k)))
 const detail=Object.fromEntries(keys.map(k=>[k,Object.fromEntries(['active','wait','wall'].map(
   f=>[f,seconds(subtotal(inCategory(k),f))]))]))
 assert.deepEqual(log.jobs.map(j=>j.id).sort(),['A','M','R'])
 const jobs=log.jobs.map(windows)
 assert.ok(jobs.every(j=>j.a>=rows[0].a&&j.stop<=rows.at(-1).b))
 const setup=inCategory('W')
 assert.equal(setup.length,4)
 const fixed=setup[0].active,send=setup[1].active,watch=W-fixed-send
 const direct=D+C,assisted=W+V+C,net=direct-assisted
 const dispatch=Math.min(...jobs.map(j=>j.a))
 assert.ok(setup[1].a<=dispatch&&dispatch<=setup[1].b)
 const overlap=(n,k)=>[true,false].map(i=>seconds(sum(inCategory(k).map(r=>intersect(r,jobs,n,i)))))
 const prior=ms(previous.operations.statusPermissionsAndRecovery)
 const byProject={}
 for(let j of log.jobs){
   const selected=(k)=>subtotal(inCategory(k).filter(x=>x.desc.startsWith(j.id+' ')))
   const direct=selected('D'),verification=selected('V'),win=windows(j)
   byProject[j.id]={direct:seconds(direct),verification:seconds(verification),completionFromDispatch:[seconds(win.last-win.a),seconds(win.stop-win.a)]}
 }
 const commonReview=V-sum(Object.values(byProject).map(x=>ms(x.verification)))
 assert.ok(commonReview>=0)
 assert.equal(D,sum(Object.values(byProject).map(x=>ms(x.direct))))
 const rare=byProject.R
 assert.ok(novelty.priorIdentifiers.length>0&&novelty.priorIdentifiers.every(x=>x.startsWith('R')))
 const noR=net-ms(rare.direct)+ms(rare.verification)
 const scale=100*(prior-watch)/prior
 const checks=setup.slice(2).map(x=>seconds(x.active))
 return {date:log.date,unit:'seconds',startUTC:p[0][0],endUTC:p.at(-1)[0],elapsed:seconds(subtotal(rows,'wall')),
  active:seconds(subtotal(rows)),excludedWait:seconds(subtotal(rows,'wait')),categorySeconds:detail,
  paired:{direct:seconds(direct),assisted:seconds(assisted),netSaved:seconds(net),costRatio:round(assisted/direct),
   commonCollectionPerRoute:seconds(C),directSynthesis:seconds(D),operations:seconds(W),verification:seconds(V),
   extraPerQuestion:round(-seconds(net)/12),note:'Times estimate assistant work. The shared corpus was collected once. Assigning all shared collection to each route cancels it from the difference.'},
  operations:{orientation:seconds(fixed),promptAndDispatch:seconds(send),monitoring:seconds(watch),checks,permissionActions:0,
   previousMonitoring:seconds(prior),monitoringReductionPercent:round(scale),previousOperations:previous.paired.assisted-previous.categorySeconds.V.activeCredited,
   previousNet:previous.paired.netSaved},
  parallel:{firstSendToLastCompletion:[seconds(Math.max(...jobs.map(j=>j.last))-dispatch),seconds(Math.max(...jobs.map(j=>j.stop))-dispatch)],
   implementation:seconds(I),implementationWithAny:overlap(1,'I'),implementationWithAll:overlap(3,'I'),collectionWithAny:overlap(1,'C'),
   assumption:'Inner windows connect observed running signals. Outer windows extend from send to first observed completion. These are observation estimates conditional on continued generation, with unknown stalls. A second of activity counts once.'},
  byProject,sharedReview:seconds(commonReview),
  sensitivity:{skipOrientation:seconds(net+fixed),noMonitoring:seconds(net+watch),noOperations:seconds(D-V),
   allDesignToWorkbench:seconds(net-S),halfCollectionToEach:{direct:round((D+C/2)/1000),assisted:round((W+V+C/2)/1000),netSaved:seconds(net)},
   noRareKeepSharedCosts:seconds(noR),noRareScaleAllSharedByTwoThirds:round((noR+(W+commonReview)/3)/1000),
   explanation:'The previous-source matches all arose in RareBurden. Remove the whole project in both arms. Keep joint readback and operations in full, then allocate two thirds as a separate sensitivity. Different topics and collection methods preclude causal comparisons across runs.'}}
}
if(import.meta.main)console.log(JSON.stringify(calculate(get('record.json'),get('previous.json'),get('../input/novelty.json')),null,2))

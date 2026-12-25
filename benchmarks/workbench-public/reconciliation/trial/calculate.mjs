// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
const sum=values=>values.reduce((a,b)=>a+b,0)
const sec=x=>x/1000
const time=s=>{
 assert.match(s,/^([01]\d|2[0-3]):[0-5]\d:[0-5]\d\.\d{3}$/)
 return Date.parse('2000-01-01T'+s+'Z')
}
function window(job){
 const first=time(job.sent)
 assert.equal(job.events.at(-1)[1],'response')
 assert.equal(job.events[0][1],'running')
 // Preserve each uninterrupted series. Never include a known pause.
 const inner=[],outer=[]
 let possible=first
 let start,previous=first,last,stop
 job.events.forEach(([at,state],i)=>{
  const t=time(at)
  assert.ok(t>=previous)
  if(state==='extension offer'){
    assert.ok(start!==undefined)
    inner.push([start,last])
    outer.push([possible,t])
    possible=undefined;start=undefined;last=undefined
  }
  else if(state==='running'){possible??=time(job.resume||at);assert.ok(possible<=t);start??=t;last=t}
  else{assert.equal(state,'response');assert.equal(i,job.events.length-1);stop=t}
  previous=t
 })
 assert.ok(start&&last&&last<=stop)
 inner.push([start,last]);outer.push([possible,stop])
 return {id:job.id,first,start,last,stop,inner,outer}
}
function overlap(row,jobs,n,inner){
 const times=jobs.flatMap(j=>inner?j.inner:j.outer)
 const bounds=[...new Set([row.a,row.b,...times.flat()])].sort((x,y)=>x-y)
 let ms=0
 for(let i=1;i<bounds.length;i++){
  const a=bounds[i-1],b=bounds[i]
  if(a<row.a||b>row.b)continue
  if(times.filter(([u,v])=>u<=a&&v>=b).length>=n)ms+=b-a
 }
 return inner?Math.max(0,ms-row.wait):Math.min(ms,row.active)
}
export function calculate(log,added){
 assert.ok(Number.isInteger(added)&&added>=0&&added<=9)
 const keys=['D','W','V','I','S','E']
 assert.equal(log.phases.at(-1)[1],'E')
 const rows=log.phases.slice(0,-1).map(([at,k,description,w],i)=>{
   const a=time(at),b=time(log.phases[i+1][0]),wait=Math.round(1000*w)
   assert.ok(keys.includes(k)&&Number.isFinite(wait)&&wait>=0&&b>a&&wait<=b-a)
   return {a,b,k,wait,description,wall:b-a,active:b-a-wait}
 })
 const forKey=k=>rows.filter(r=>r.k===k)
 const total=(k,field='active')=>sum(forKey(k).map(r=>r[field]))
 const [D,W,V,I,S,E]=keys.map(k=>total(k))
 const excluded=sum(rows.map(r=>r.wait))
 const gap=sum(log.gaps.map(([x,y])=>{
   const a=time(x),b=time(y)
   assert.ok(b>a&&rows.some(r=>r.a<=a&&r.b>=b&&r.wait>=b-a))
   return b-a
 }))
 const elapsed=rows.at(-1).b-rows[0].a
 assert.equal(D+W+V+I+S+E+excluded,elapsed)
 assert.deepEqual(log.jobs.map(j=>j.id).sort(),['A','M','R'])
 const jobs=log.jobs.map(window)
 assert.ok(jobs.every(j=>j.first>=rows[0].a&&j.stop<=rows.at(-1).b))
 const joint=n=>[true,false].map(inner=>sec(sum(forKey('I').map(r=>overlap(r,jobs,n,inner)))))
 const [pre,dispatch,...controls]=forKey('W')
 assert.ok(jobs.every(j=>j.first>=dispatch.a&&j.first<=dispatch.b))
 const interaction=sum(controls.map(r=>r.active))
 const origin=Math.min(...jobs.map(j=>j.first))
 const assisted=W+V,net=D-assisted
 return {
  unit:'seconds',elapsed:sec(elapsed),excludingWaits:sec(elapsed-excluded),
  toolWait:sec(excluded-gap),estimatedInterruption:sec(gap),
  phases:Object.fromEntries(keys.map(k=>[k,{wall:sec(total(k,'wall')),active:sec(total(k)),excluded:sec(total(k,'wait'))}])),
  access:sec(pre.active),briefAndSend:sec(dispatch.active),controlChecks:sec(interaction),
  direct:sec(D),workbenchWithChecks:sec(assisted),substitutionNet:sec(net),
  netIncludingImplementation:sec(net-I),
  ifMonitoringFree:sec(net+interaction),ifAllSetupFree:sec(D-V),
  chargingFullDirectVerification:sec(-assisted),
  ifRecoveryCountedAsDirect:sec(net+gap),
  added,secondsPerAddition:added?Math.round(assisted/added)/1000:null,
  activeImplementation:sec(I),implementationDuringOneOrMore:joint(1),implementationDuringAllThree:joint(3),
  batchElapsedBracket:[sec(Math.max(...jobs.map(j=>j.last))-origin),sec(Math.max(...jobs.map(j=>j.stop))-origin)],
  observedFinishBrackets:jobs.map(j=>({id:j.id,sinceSubmission:[sec(j.last-j.first),sec(j.stop-j.first)]})),
  interpretation:'Brackets use sampled UI indicators with continuous busy status assumed between samples. Separate busy intervals preserve the work before an extension offer. Known pauses are removed from the overlap estimate. Server activity and exact response timestamps were not measured. Active time is a phase-based proxy. Equal slot counts do not imply equal research value.'
 }
}

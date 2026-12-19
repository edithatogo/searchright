// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
const {phases,jobs,previous}=JSON.parse(readFileSync(new URL('log.json',import.meta.url)))
const t=s=>Date.parse('2026-12-17T'+s+'Z')
const metrics={},byPhase=[]
let implementationAlongsideAny=0,allLower=0,allUpper=0
const first=Math.min(...jobs.map(j=>t(j.sent)))
const last=Math.max(...jobs.map(j=>t(j.last)))
const finish=Math.max(...jobs.map(j=>t(j.done)))
assert.equal(jobs.length,3)
for(const j of jobs)assert(t(j.sent)<=t(j.live)&&t(j.live)<=t(j.last)&&t(j.last)<=t(j.done))
for(let i=0;i<phases.length-1;i++){
 const [start,label,wait]=phases[i]
 const k=label[0],a=t(start),b=t(phases[i+1][0])
 const wall=(b-a)/1000,active=k==='E'?0:wall-wait
 assert(wall>=wait&&wait>=0)
 const u=metrics[k]??={wall:0,wait:0,active:0}
 u.wall+=wall;u.wait+=wait;u.active+=active
 byPhase.push({start,label,wall,wait,active})
 if(k==='I'){
   if(jobs.some(j=>t(j.live)<=a&&t(j.last)>=b))implementationAlongsideAny+=active
   if(jobs.every(j=>t(j.live)<=a&&t(j.last)>=b))allLower+=active
   if(jobs.every(j=>t(j.live)<b&&t(j.done)>a))allUpper+=active
 }
}
const {W,D,I,S,E}=metrics
const cost=(start,end)=>byPhase.slice(start,end).filter(p=>p.label.startsWith('W:')).reduce((a,x)=>a+x.active,0)
const check=phases.findIndex(p=>p[1].startsWith('W:collect'))
const setup=cost(0,3),coordination=cost(3,check),verification=cost(check)
assert(Math.abs(setup+coordination+verification-W.active)<.001)
const net=D.active-W.active
const priorNet=previous.direct-previous.assisted
const output={
 unit:'seconds',clock:'UTC',metrics,setup,coordination,verification,
 directIncludingCommon:D.active+I.active+S.active,assistedIncludingCommon:W.active+I.active+S.active,
 netActiveSaved:net,ifSetupWereFree:net+setup,
 previousNet:priorNet,changeInNet:net-priorNet,lessCoordinationAndSetup:previous.setupAndCoordination-setup-coordination,
 serviceWindowFromFirstSend:[(last-first)/1000,(finish-first)/1000],
 observedElapsed:(t(phases.at(-1)[0])-t(phases[0][0]))/1000,
 implementationAlongsideAny,allLower,allUpper,
 directSequentialReconstruction:D.wall+I.wall+S.wall,assistedOccupiedWall:W.wall+I.wall+S.wall,
 byPhase
}
console.log(JSON.stringify(output,(k,v)=>typeof v==='number'?Math.round(v*1000)/1000:v,2))
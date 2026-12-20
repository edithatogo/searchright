// SPDX-License-Identifier: Apache-2.0
import {readFileSync as read} from 'node:fs'
import assert from 'node:assert/strict'
import {calculate} from './calculate.mjs'
import {audit} from '../batch.mjs'
import {coverage} from '../coverage.mjs'
import {digest} from '../match.mjs'
const root=new URL('../',import.meta.url)
const from=f=>read(new URL(f,root),'utf8')
const round=n=>Math.round(n*1000)/1000
// The original calculator calls any paused interval an extension offer.
// Keep actual causes and click times in the ledger. For overlap the next
// positive activity observation, not the click, starts the next interval.
export function clockInput(log){
 const clock=structuredClone(log)
 for(const job of clock.jobs){
   let paused=false,count=0
   for(const e of job.events){
     if(e[1]==='running'){
       if(paused)assert.ok(job.resumes[count-1]<=e[0])
       paused=false
     }else if(e[1]==='response')assert.ok(!paused)
     else{
       assert.ok(!paused&&['public database request','extension offer','other prompt'].includes(e[1]))
       assert.ok(job.resumes[count]>=e[0])
       paused=true
       count++
       e[1]='extension offer'
     }
   }
   assert.equal(count,job.resumes?.length||0)
   delete job.resume
 }
 return clock
}
export function summary(log){
 const data=audit(['M','R','A'])
 const {screening,totals}=data
 const time=calculate(clockInput(log),totals.added)
 // The prior clock exposes a hypothetical that assigns interruption time
 // to direct effort. It does not apply to a disconnected browser.
 delete time.ifRecoveryCountedAsDirect
 const {direct,substitutionNet,workbenchWithChecks,phases,activeImplementation}=time
 const startup=from('trial/start.sha256').trimEnd().split('\n')
 for(const row of startup){
   const [hash,path]=row.split('  ')
   assert.ok(/^(?:trial\/)?[\w.-]+\.mjs$/.test(path))
   assert.equal(digest(from(path)),hash,'Frozen implementation changed')
 }
 const pre=log.phases.findIndex(t=>t[1]==='D')
 assert.ok(pre>=0)
 const textTime=x=>Date.parse(log.date+'T'+x+'Z')
 const later=textTime(log.phases[pre+1][0])-textTime(log.directDraftStarted)
 assert.ok(later>=0&&later<=phases.D.wall*1000)
 const draftCeiling=round(Math.min(direct,later/1000))
 const recovery=log.phases.reduce((n,[start,k,,wait],i)=>{
    if(k!=='W'||start<log.gaps.at(-1)[1])return n
    return n+(textTime(log.phases[i+1][0])-textTime(start))/1000-wait
 },0)
 const diagnostic=['M','R','A'].flatMap(p=>JSON.parse(from('data/'+p+'.typography.json')))
 const credited=data.sections.flatMap(r=>r.rows).filter(r=>r.disposition==='added')
 const checks=data.sections.flatMap(g=>g.rows).flatMap(r=>r.checks)
 return {
   ...time,counts:totals,screening,coverage:coverage(data.sections).counts,
   pauseTypes:log.jobs.map(j=>[j.id,j.events.filter(e=>!['response','running'].includes(e[1])).map(e=>e[1])]),
   pauseAccounting:'Each prompt breaks the sampled activity interval. When there is just one busy sample before a prompt, no positive lower overlap is measurable. Zero lower bounds do not establish inactivity.',
   projects:data.sections.map(({project,count,added,strict,repairs,overlap,held})=>({project,count,added,strict,repairs,overlap,held})),
   frozenFiles:startup.length,
   providerRecords:diagnostic.length,diagnosticOnlyAddedOccurrences:diagnostic.flatMap(d=>d.added).length,
   costOfSecondOpinion:workbenchWithChecks,
   costPerUncorrectedAddition:totals.strict?round(workbenchWithChecks/totals.strict):null,
   activeWithoutImplementation:round(time.excludingWaits-activeImplementation),
   directPacketWritingUpperBound:draftCeiling,
   netIfPacketRequiredInBothArms:round(substitutionNet-draftCeiling),
   netIfAllDirectRechecked:round(-workbenchWithChecks),
   recoveryActive:round(recovery),netWithoutRecovery:round(substitutionNet+recovery),
   activeCoordinationExcludingRecovery:round(time.controlChecks-recovery),
   elapsedExcludingInterruption:round(time.elapsed-time.estimatedInterruption),
   netChargingToolWaits:round(phases.D.wall-phases.W.wall-phases.V.wall+time.estimatedInterruption),
   netExcludingAccess:round(substitutionNet+time.access),
   credited:credited.map(r=>r.id),manualOverrides:checks.filter(r=>Object.keys(r.scope).length).length,
   limits:[
    'D minus W and V is a hypothetical substitution. This experiment actually paid both costs. The direct packet is input to the verification system. Requiring the full direct review in both workflows makes all assisted work incremental.',
    'The packet-writing window includes scientific judgement. Its full elapsed duration is an upper bound on formatting effort. Treat this as a sensitivity only.',
    'Communication, interpretation and tool orchestration use phase boundaries. Tool waits are subtracted. These are estimates of agent effort. Timestamps cannot measure personal workload.',
    'One reviewer and different topics from earlier runs prevent attributing differences to automation. The new lineage, typography and sensitivity modules never decide credit.',
    'Preparation of the distribution archive, subsequent tests and repository delivery are outside the timed research window.'
   ]
 }
}
if(import.meta.main){
 const result=summary(JSON.parse(from('trial/timing-public.json')))
 if(process.argv.includes('--check'))assert.deepEqual(result,JSON.parse(from('trial/results.json')))
 console.log(JSON.stringify(result,null,2))
}

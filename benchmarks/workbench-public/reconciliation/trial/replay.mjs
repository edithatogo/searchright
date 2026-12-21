// SPDX-License-Identifier: Apache-2.0
import {readFileSync as read} from 'node:fs'
import assert from 'node:assert/strict'
import {calculate} from './calculate.mjs'
import {audit} from '../batch.mjs'

export function summary(log){
  const {totals,sections,screening}=audit(['M','R','A'])
  const time=calculate(log,totals.added)
  const strict=totals.strict
  const round=x=>Math.round(1000*x)/1000
  const sensitivity={}
  if(log.allocation){
    const {start,end,observed}=log.allocation
    const i=log.phases.findIndex(row=>row[0]===start)
    assert.ok(i>=0&&log.phases[i+2][0]===end)
    assert.equal(round(log.phases[i][3]+log.phases[i+1][3]),observed[3])
    for(const kind of ['I','V']){
      const alt=structuredClone(log)
      alt.phases.splice(i,2,[start,kind,observed[2],observed[3]])
      const estimate=calculate(alt,totals.added)
      sensitivity[kind==='I'?'lookupAllImplementation':'lookupAllVerification']=estimate.substitutionNet
      assert.equal(estimate.netIncludingImplementation,time.netIncludingImplementation)
    }
  }
  const extra=log.finalCitationReview
  const utc=t=>Date.parse(log.date+'T'+t+'Z')
  const followup=round((utc(extra.end)-utc(extra.start))/1000-extra.wait)
  assert.ok(extra.wait>=0&&followup>=0&&utc(extra.start)>=utc(log.phases.at(-1)[0]))
  const inclusive={
    additionalVerification:followup,verification:round(time.phases.V.active+followup),
    assisted:round(time.workbenchWithChecks+followup),
    net:round(time.substitutionNet-followup),
    netIncludingTimedImplementation:round(time.netIncludingImplementation-followup),
    withoutMonitoring:round(time.ifMonitoringFree-followup),
    secondsPerAddition:totals.added?round((time.workbenchWithChecks+followup)/totals.added):null,
    elapsedThroughCitationReview:round((utc(extra.end)-utc(log.phases[0][0]))/1000)
  }
  return {
    inclusive,...time,strict,strictCostSeconds:strict?round(time.workbenchWithChecks/strict):null,
    totalCostAsAddition:time.workbenchWithChecks,
    allActiveIncludingCommonDesign:time.excludingWaits,
    sensitivity,
    assistedWithoutObservation:round(time.briefAndSend+time.access+time.phases.V.active),
    counts:totals,screening,
    projects:sections.map(({project,count,added,strict,overlap,held,repairs})=>({project,count,added,strict,overlap,held,repairs})),
    limits:[
      'Direct work includes preparing structured independent data. Verification includes reading, manually normalising the proposals, checking sources and deciding credit.',
      'Implementation time includes coding and testing against public metadata. The overlapping part is a range based on sampled job activity, not additional savings.',
      'The rate parser and scope safeguards were added during implementation. Final replay suggestions are not evidence of effort avoided during this run.',
      'Unknown exact finish times, estimated phase boundaries and changing subjects preclude causal comparisons of runs. Packaging and GitHub delivery follow the experiment.'
    ]
  }
}

if(import.meta.main){
  const load=f=>JSON.parse(read(new URL(f,import.meta.url)))
  const result=summary(load('timing-public.json'))
  if(process.argv.includes('--check'))assert.deepEqual(result,load('results.json'))
  console.log(JSON.stringify(result,null,2))
}

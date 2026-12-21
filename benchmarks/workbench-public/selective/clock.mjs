// SPDX-License-Identifier: Apache-2.0
// Compare only the incremental work. A blocked browser is not active effort.
// All durations are in milliseconds. The primary result is conservative:
// supplied evidence must meet the declared acceptance criteria to displace work.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
export function measure({timeline,sent,lastObservedWorking,observedBy,accepted,earlyIntakeMs}) {
  const t=Date.parse
  const times={common:0,setup:0,direct:0,monitor:0,verification:0,implementation:0,otherResearch:0}
  const start=t(timeline[0].start), end=t(timeline.at(-1).end)
  assert.ok(start<t(sent) && t(sent)<=t(lastObservedWorking) && t(lastObservedWorking)<=t(observedBy) && t(observedBy)<=end)
  let prior=start, waited=0, overlap=0
  for (const row of timeline) {
    const a=t(row.start), b=t(row.end), d=b-a
    assert.equal(a,prior,'Gap or overlap')
    assert.ok(d>0 && Object.hasOwn(times,row.kind))
    assert.ok(Number.isSafeInteger(row.blockedMs) && row.blockedMs>=0 && row.blockedMs<=d)
    times[row.kind]+=d-row.blockedMs
    waited+=row.blockedMs
    // Credit only complete foreground intervals bounded by a running observation.
    if(row.kind==='implementation' && a>=t(sent) && b<=t(lastObservedWorking)) overlap+=d-row.blockedMs
    prior=b
  }
  assert.equal(Object.values(times).reduce((a,b)=>a+b,0)+waited,end-start)
  assert.ok(typeof accepted==='boolean' && times.direct>0 && times.verification>0)
  assert.ok(Number.isSafeInteger(earlyIntakeMs) && earlyIntakeMs>=0 && earlyIntakeMs<=times.setup)
  const overhead=times.setup+times.monitor+times.verification
  const fallback=accepted?0:times.direct
  const direct=times.direct,assisted=overhead+fallback
  return {elapsed:end-start,blocked:waited,foreground:times,confirmedImplementationDuringOutstandingRequest:overlap,
    minimumOutstanding:t(lastObservedWorking)-t(sent),
    incremental:{direct,overhead,fallback,assisted,netSaved:direct-assisted},
    scenarios:{fullReplacement:direct-overhead,noReplacement:-overhead,
      fullReplacementWithSharedIntake:direct-overhead+earlyIntakeMs,
      fullReplacementWithoutMonitoring:direct-times.setup-times.verification,
      noMonitoringOrSharedIntakeFullReplacement:direct-times.setup-times.verification+earlyIntakeMs}}
}
if(import.meta.main) console.log(JSON.stringify(measure(JSON.parse(readFileSync(new URL('trial.json',import.meta.url)))),null,2))

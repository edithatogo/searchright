// SPDX-License-Identifier: Apache-2.0
// Node.js with standard library only. Run node score.mjs --test or node score.mjs answers.json
import {readFileSync} from 'node:fs'
import {strict as assert} from 'node:assert'
const reference = JSON.parse(readFileSync(new URL('key.json',import.meta.url),'utf8'))
function compare(expected, actual, path, result) {
  if (expected === null || typeof expected !== 'object') {
    result.fields++
    if (actual !== expected) result.errors.push(path)
    return
  }
  if (actual === null || typeof actual !== 'object' || Array.isArray(actual)!==Array.isArray(expected)) {
    result.errors.push(path+' [missing or wrong shape]')
    actual = Array.isArray(expected) ? [] : {}
  }
  for (const k of Object.keys(actual)) {
    if (!Object.hasOwn(expected,k)) result.errors.push(path+'.'+k+' [extra]')
  }
  for (const [k,v] of Object.entries(expected)) compare(v,actual[k],path+'.'+k,result)
}
function score(input) {
  const result = {fields:0,errors:[]}
  compare(reference,input,'answer',result)
  result.pass = result.errors.length === 0
  return result
}
const tests = [
  a=>a.DAPA.trials++,
  a=>a.DAPA.pooled[2]=0,
  a=>a.DAPA.primary.reverse(),
  a=>a.EMPEROR.pooled[4]=0.8,
  a=>a.EMPEROR.new_participants=5988,
  a=>a.US_SMA.abstract_ma[2]=9,
  a=>a.US_SMA.abstract_ny[3]=34,
  a=>a.US_SMA.full_ny[1]=650000,
  a=>a.US_SMA.full_ma[4]=50.15,
  a=>a.other_SMA.australian_outcomes_add_denominator=true,
  a=>a.SMA_approvals.zolgensma[1]=a.SMA_approvals.zolgensma_full,
  a=>a.comparators.payer_coverage=false,
  a=>delete a.comparators.payer_coverage,
  a=>a.DAPA.trials='2',
  a=>a.EMPEROR.other=1,
  a=>a.SMA_approvals=null
]
const input = process.argv[2]
if (input === '--test') {
  const positive = score(structuredClone(reference))
  assert(positive.pass)
  for (const change of tests) {
    const v = structuredClone(reference)
    change(v)
    assert(!score(v).pass, String(change))
  }
  console.log(JSON.stringify({cases:Object.keys(reference).length,fields:positive.fields,positive:1,rejectedControls:tests.length}))
} else if (input) {
  const result = score(JSON.parse(readFileSync(input,'utf8')))
  console.log(JSON.stringify(result,null,2))
  process.exitCode = result.pass ? 0 : 1
} else {
  console.error('Run node score.mjs --test or node score.mjs answers.json. Review links, endpoint definitions and caveats separately.')
  process.exitCode = 2
}

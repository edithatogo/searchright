// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {digest} from '../resolution/match.mjs'
const round=x=>Number(x.toFixed(6))

function interval(triple,reference) {
  assert.equal(triple.length,3)
  const [estimate,lower,upper]=triple
  assert.ok(triple.every(Number.isFinite) && lower<=estimate && estimate<=upper)
  if (reference===1) assert.ok(lower>0)
  else assert.ok(lower>=-100 && upper<=100)
  return {estimate,lower,upper,includesNull:lower<=reference && reference<=upper}
}

function summary({percent,hr,rd}) {
  assert.ok(percent.length===2 && percent.every(n=>Number.isFinite(n) && n>=0 && n<=100))
  const absolute=interval(rd,0),relative=interval(hr,1)
  const delta=round(percent[0]-percent[1])
  assert.ok(Math.abs(delta-absolute.estimate)<0.151,'Check arm order or rounding')
  return {delta,absolute,relative,intervalsDifferOnNull:absolute.includesNull!==relative.includesNull}
}

// Within each stratum Table 3 orders PCI before CABG. These are denominators
// for a component of the outcome. Never promote them to composite denominators.
export function components({strata,unknown,protocol,universal},total) {
  assert.ok(Number.isSafeInteger(unknown) && unknown>=0)
  const sum=xs=>xs.reduce((a,b)=>a+b,0)
  for(const row of [strata,protocol,universal]) {
    assert.equal(row.length,4)
    assert.ok(row.every((n,i)=>Number.isSafeInteger(n) && n>0 && n<=strata[i]))
  }
  assert.equal(sum(strata)+unknown,total)
  const combine=row=>({pci:row[0]+row[2],cabg:row[1]+row[3],total:sum(row)})
  return {classified:sum(strata),unknown,protocol:combine(protocol),universal:combine(universal),
    compositeDenominator:null,independentTrial:false}
}

export function calculate(data) {
  const {trials,definitions,total,protocol,hybrid}=data
  assert.deepEqual([...trials].sort(),['EXCEL','NOBLE','PRECOMBAT','SYNTAX'])
  assert.deepEqual([...definitions].sort(),['EXCEL','SYNTAX'])
  assert.equal(total,4394)
  assert.equal(data.nobleCoveragePercent,46)
  const a=summary(protocol), b=summary(hybrid)
  return {components:components(data.bergmark,total),protocol:a,hybrid:b,assignedTotal:total,
    definedTrials:definitions,protocolFallback:trials.filter(t=>!definitions.includes(t)),
    sameDirection:Math.sign(a.delta)===Math.sign(b.delta),
    shiftInDisplayedDifferencePoints:round(b.delta-a.delta),
    fullyHarmonised:false, independentReplication:false, definitionInteraction:null,
    excelAlone:null,effectiveEndpointN:null,
    limit:'Paired uncertainty requires a joint reanalysis. Do not add procedural counts to a first-event composite.'}
}
if(import.meta.main) {
  const record=JSON.parse(readFileSync(new URL('./record.json',import.meta.url)))
  const html=readFileSync(process.argv[2])
  assert.equal(digest(html),record.sources.acs.sha256,'Review changed source before reuse')
  const body=html.toString().replace(/<[^>]+>/g,' ').replace(/\s+/g,' ')
  const table=body.split('Table 3. Clinical Outcomes After PCI vs CABG')[1]?.split('Open in a new tab')[0]
  assert.match(table,/ACS No ACS .*PCI CABG PCI CABG/)
  for(const [name,tag] of [['All-cause death','strata'],['Procedural MI (protocol)','protocol'],['Procedural MI (UDMI)','universal']]) {
    const tail=table.split(name)[1]
    assert.ok(tail)
    const n=Array.from(tail.matchAll(/\d+\/(\d+) \(/g),m=>Number(m[1])).slice(0,4)
    assert.deepEqual(n,record.observations.bergmark[tag])
  }
  assert.match(body,/for 1 patient, ACS status was not known/)
  console.log('Table 3 stratum and procedural MI denominators match.')
}

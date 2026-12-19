// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import {requireThat,sha} from './core.mjs'
import {parse} from './csv.mjs'
import {identity,registry} from './provenance.mjs'
import {matrix} from './estimands.mjs'

const digest='a52ec5ac39acc16fe00ad1f71e266dd37043353d4efd4b16046bd3b8878a90b8'
const measures={
  HR:'hazard ratio', OR:'odds ratio','generalised OR':'generalised odds ratio',
  'geometric mean ratio':'geometric mean ratio',points:'mean difference','percentage points':'mean difference'
}
export function calibration(file=new URL('../data/prior-effects.csv',import.meta.url)){
  const bytes=readFileSync(file)
  requireThat(sha(bytes)===digest,'Check the frozen effects file')
  const {records}=parse(bytes.toString())
  const reg=registry()
  const profiles=records.map(r=>{
    const parent=reg.rows.get(r.id)
    requireThat(parent?.family===r.family && reg.lookup(r.source).ids.includes(r.id),'Unlinked effect '+r.key)
    const components=r.outcome==='CV death or HF admission'?['CV death','HF admission']:
      ['MACE','CV composite','major ischaemic events','kidney composite 40%','kidney composite 57%'].includes(r.outcome)?null:
      r.outcome==='stroke or death'?['stroke','death']:[r.outcome]
    const counting=r.period==='time to first'?'first':
      ['weight change','UACR','utility-weighted mRS'].includes(r.outcome)?'continuous':
      r.outcome==='mRS ordinal shift'?'fixed-time':null
    return {id:r.key,source:identity(r.source),locator:r.id+' / '+r.outcome,groups:[r.family],
      population:null,intervention:null,analysis:null,strategy:null,role:null,
      death:components?.some(c=>c.endsWith('death'))?'component':null,
      measure:measures[r.unit],components,control:r.control,origin:r.start,
      horizon:r.period==='time to first'?null:r.period,counting,note:'Partial mapping from the earlier effect table'}
  })
  return {profiles,effects:records}
}
export function calibrationAudit(){
  const {profiles}=calibration()
  const {comparisons,counts}=matrix(profiles)
  const summary=Object.fromEntries(Object.entries(Object.groupBy(comparisons,x=>x.decision)).map(([k,v])=>[k,v.length]))
  return {profiles:profiles.length,pairs:comparisons.length,summary,counts,
    unresolvedPairs:comparisons.filter(c=>c.decision==='resolve gaps').map(c=>[c.left,c.right]),
    note:'Prior case metadata is incomplete. Matching selected fields still requires manual source work.'}
}

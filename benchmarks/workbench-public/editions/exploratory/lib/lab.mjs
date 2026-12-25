// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import {attrition} from './threshold.mjs'
import {contrast} from './contrast.mjs'
import {joint} from './joint.mjs'
import {selection} from './selection.mjs'
import {history} from './history.mjs'
import {reuse} from './reuse.mjs'
const load=name=>JSON.parse(readFileSync(new URL('../examples/'+name+'.json',import.meta.url)))
const percent=n=>(100*n).toFixed(1)+'%'
const label=v=>v.map(percent).join(' to ')
const span=v=>v.map(x=>x.toFixed(2)).join(' to ')
const counts=v=>v.counts.join(' to ')
const series=(min,max,compute)=>Array.from({length:max-min+1},(_,i)=>compute(i+min))
export function scenarios(){
 const m=load('score'),s=load('joint'),a=load('selection'),h=load('history')
 const score=series(0,m.second.n,k=>{
   const x=attrition({...m,second:{...m.second,responders:k}})
   const same=x.possibleEquality
   return {label:k+' / 57',value:span(x.observed.meanDifference),
     detail:'Full-group response difference under all missing-score assignments ranges from '+label(x.fullResponseDifference)+'. '+(same?'The observed counts allow exactly equal means at '+Array.from({length:same.numberOfCommonMeans},(_,i)=>same.commonRange[0]+i).join(', ')+'.':'No identical mean on these two integer grids.')}
 })
 const pairs=series(65,75,n=>{
   const x=joint({...s,paired:n})
   return {label:n+' pairs',value:counts(x.ranges.markerOnly),
     detail:counts(x.ranges.both)+' people could meet both criteria. The proportion of all measured pairs with marker response alone could be '+label(x.ranges.markerOnly.fractionOfPairs)+'.'}
 })
 const bias=series(0,100,v=>{
   const x=selection({...a,external:[v/100,v/100]})
   return {label:v+'%',value:x.nullRiskRatio[0].toFixed(3),
     detail:'The treated risk stays at 7%. The external risk is '+percent(x.externalRisk[0])+'. To see a risk ratio of 0.50 under these assumptions the external cohort would need '+percent(x.requiredExternalHighRiskFraction)+' in the higher-risk stratum.'}
 })
 const dates=[...new Set(h.events.flatMap(e=>[e.date,e.recorded]).concat(h.through))].sort().map(d=>{
   const summary=knownBy=>history({...h,asOf:d,knownBy}).groups.map(g=>g.market+' · '+g.state+' ('+g.trail.at(-1).kind+')').join(' / ')||'No dated record yet'
   return {label:d,value:summary(h.through),detail:'With only the selected sources dated by this point — '+summary(d)+'.'}
 })
 const reuseResults=['M','R','A'].map(k=>reuse(load('reuse-'+k)))
 const visits=contrast(load('contrast')).grid.map(q=>({label:q.rho.toFixed(2),value:span(q.interval),
   detail:'Week 64 minus week 40 is +2.76 points. At this assumed correlation the interval '+(q.includesZero?'includes':'excludes')+' zero.'}))
 return {score,pairs,bias,dates,reuseResults,visits}
}
export function panels(data){
 const specs=[
 ['score',12,'Methods laboratory · published starting counts','Can a response gap coexist with equal means?',
 'VAPOUR recorded pain below 4 in 24 of 55 versus 12 of 57 at day 14. Change just the second count to explore hypothetical alternatives. Scores are integers from 0 to 10.',
 'Second group with pain below 4','Possible observed mean difference, first minus second',
 'These are mathematical limits from counts alone. Actual means require separate observations. The 61 versus 59 full-group calculation assumes missing scores exist even if an outcome was undefined after death. No sampling uncertainty included.',
 ['M1','M2']],
 ['pairs',5,'RareBurden · fictional cohort','How often can the marker improve alone?',
 'Of 100 people, 80 of 90 have an early marker response and 35 of 75 have later symptom relief. Vary the number assessed at both visits.',
 'People assessed twice','Marker response without symptom relief, among pairs',
 'The endpoints of separate ranges may require different joint tables. A lesion count cannot fill a person-level table. These examples do not validate a surrogate.',
 []],
 ['bias',40,'Medicines Atlas · fictional cohort','Could baseline risk explain an apparent benefit?',
 'Assume 5% and 25% one-year event risks in two strata in both groups. Ten percent of treated people are in the higher-risk stratum. Vary this share among external controls.',
 'Higher-risk share among controls','Expected treated to external risk ratio with no treatment effect',
 'Both groups have the same event definition, time origin and follow-up. This example does not convert any published hazard ratio into a risk ratio.',
 []],
 ['dates',data.dates.length-1,'Medicines Atlas · official records','When did an exit take effect?',
 'Ocaliva in the EU and US. Compare reconstructed events with what the included documents alone can establish by the selected day. The EU notice was dated 3 December 2024. The US withdrawal notice documents an earlier request.',
 'Selected date','Event history reconstructed through December 2025',
 'Exit decisions only. Missing entries leave market availability unknown. A safety warning and a sponsor request each leave withdrawal unconfirmed.',
 ['A8','A5','A6']],
 ['visits',50,'RareBurden · published estimates','Did the pain advantage diminish?',
 'Pain interference differences were −5.02 at week 40 and −2.26 at week 64. The two estimates come from the same trial. Move the slider to vary their unknown correlation.',
 'Correlation between estimates','Approximate 95% interval for the difference in effects',
 'A symmetric normal approximation excludes zero above correlation 0.795. This applies to estimated contrasts, not individual scores. Obtain the model covariance and check multiplicity before inferring change.',
 ['R4']]
 ]
 return specs.map(([id,initial,kicker,title,intro,control,measure,caveat,refs])=>({id,initial,kicker,title,intro,control,measure,caveat,refs,points:data[id]}))
}

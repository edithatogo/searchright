// SPDX-License-Identifier: Apache-2.0
import {integer} from './threshold.mjs'

// Sharp bounds for the observed intersection of two measured samples.
// Each response count covers its entire sample, including unpaired observations.
export function joint({cohort,marker,symptom,paired,unit}){
  if(unit!=='person') throw Error('One person per observation required')
  integer(cohort,1,1e8)
  for(const m of [marker,symptom]){
    integer(m.n,1,cohort)
    integer(m.yes,0,m.n)
  }
  integer(paired,Math.max(0,marker.n+symptom.n-cohort),Math.min(marker.n,symptom.n))
  const possible=m=>[Math.max(0,m.yes-m.n+paired),Math.min(paired,m.yes)]
  const [a,b]=possible(marker),[c,d]=possible(symptom)
  // Extreme feasible margins suffice for each cell. The two margin choices
  // vary independently because the unpaired parts are disjoint.
  const tables=[]
  for(const x of new Set([a,b])) for(const y of new Set([c,d])){
    for(const z of new Set([Math.max(0,x+y-paired),Math.min(x,y)])){
      tables.push({both:z,markerOnly:x-z,symptomOnly:y-z,neither:paired-x-y+z,
        unpairedMarkerYes:marker.yes-x,unpairedSymptomYes:symptom.yes-y})
    }
  }
  const ranges={}
  for(const key of ['both','markerOnly','symptomOnly','neither']){
    const col=tables.map(t=>t[key])
    const low=Math.min(...col),high=Math.max(...col)
    ranges[key]={counts:[low,high],fractionOfPairs:paired?[low/paired,high/paired]:null,
      witnessIndices:[col.indexOf(low),col.indexOf(high)]}
  }
  return {paired,ranges,tables,warning:'Separate cell bounds in measured pairs. Extrema need not coincide. No identification of causal or trial-level surrogacy.'}
}

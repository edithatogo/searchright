// SPDX-License-Identifier: Apache-2.0
import {calibration,calibrationAudit} from './calibration.mjs'
import {compare,matrix,differenceBounds} from './estimands.mjs'
import {outcomes} from './events.mjs'
import {json,requireThat,indexBy,fields} from './core.mjs'
export function example(file=new URL('../examples/events.json',import.meta.url)){
  const {arms,horizon}=fields(json(file),['arms','horizon'])
  fields(arms,['A','B'])
  const a=outcomes(arms.A,horizon),b=outcomes(arms.B,horizon)
  const reduce=x=>({assigned:x.n,known:x.n-x.unknownFirst,events:x.patientsAdmitted})
  return {horizon,A:a,B:b,firstEventBounds:differenceBounds(reduce(a),reduce(b)),
    warning:'The inputs are fictional. Frequency per person-time, first-event incidence and first event or death answer distinct questions.'}
}
export function methods(command,params){
  if(command==='effects')return calibrationAudit()
  if(command==='profiles')return calibration().profiles
  if(command==='compare'){
    const [x,y]=params
    const idx=indexBy(calibration().profiles)
    requireThat(params.length===2&&x!==y&&idx.has(x)&&idx.has(y),'Choose two different profile keys from profiles')
    return compare(idx.get(x),idx.get(y))
  }
  if(command==='matrix')return matrix(json(params[0]))
  if(command==='events')return example(...params)
  if(command==='binary'){
    const {treatment,control}=fields(json(params[0]),['treatment','control'])
    return differenceBounds(treatment,control)
  }
  return undefined
}

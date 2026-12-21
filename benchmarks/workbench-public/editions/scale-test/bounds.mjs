// SPDX-License-Identifier: Apache-2.0
// Calculate identified ranges for a fixed set of eligible index records.
import {readFileSync} from 'node:fs'
import {pathToFileURL} from 'node:url'
function count(x,name){
  if(!Number.isSafeInteger(x)||x<0)throw new TypeError(name+' must be a nonnegative safe integer')
  return x
}
export function bounds({eligible,linked,unlinked,knownMisses=0}){
  count(linked,'linked')
  count(knownMisses,'knownMisses')
  if(unlinked!==null)count(unlinked,'unlinked')
  if(eligible===null)return {status:'missing eligible denominator',lower:null,upper:null}
  count(eligible,'eligible')
  if(linked>eligible-knownMisses)throw new RangeError('Linked and known misses exceed eligibility')
  if(!eligible)return {status:'empty eligible population',lower:null,upper:null}
  const room=eligible-knownMisses-linked
  const maxLinked=linked+(unlinked===null?room:Math.min(unlinked,room))
  return {status:maxLinked===linked?'point':'range',lower:linked/eligible,upper:maxLinked/eligible,minLinked:linked,maxLinked}
}
export function scenarios(record){
  const b=bounds(record)
  if(b.lower===null)return []
  const span=b.maxLinked-b.minLinked
  return [...new Set([0,Math.floor(span/4),Math.floor(span/2),Math.floor(span*3/4),span])].map(extra=>({
    extra,completed:b.minLinked+extra,percent:100*((b.minLinked+extra)/record.eligible)
  }))
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href){
  if(!process.argv[2])throw Error('Run node bounds.mjs partners.json')
  const examples=JSON.parse(readFileSync(process.argv[2],'utf8'))
  console.log(JSON.stringify(examples.records.map(z=>({label:z.label,...bounds(z),scenarios:scenarios(z)})),null,2))
}

// SPDX-License-Identifier: Apache-2.0
import {day} from './types.mjs'
const eventTypes=new Set(['first','refused','withdrawn application','withdrawn authorisation','opinion','conversion','extension'])
export function timeline(events,brand,jurisdiction){
  if(!brand||!['US','EU'].includes(jurisdiction))throw Error('Expected product and jurisdiction')
  const selected=[]
  for(const r of events){
    if(typeof r.brand!=='string'||!r.brand.trim()||!eventTypes.has(r.type)||
       !['US','EU'].includes(r.jurisdiction))throw Error('Unrecognised event')
    if(!r.source||!r.locator||!r.indication)throw Error('Missing evidence')
    const u=new URL(r.source)
    const regulator=r.jurisdiction==='US'?/(^|\.)fda\.gov$/:/(^|\.)(ema|ec)\.europa\.eu$/
    if(u.protocol!=='https:'||!regulator.test(u.hostname)||u.username||u.password)throw Error('Unexpected regulator')
    if(!day(r.date))throw Error('Missing date')
    if(r.brand.toLowerCase()===brand.toLowerCase()&&r.jurisdiction===jurisdiction)selected.push(r)
  }
  selected.sort((a,b)=>a.date.localeCompare(b.date))
  const original=selected.filter(x=>x.type==='first')
  const dates=[...new Set(original.map(x=>x.date))]
  const first=dates.length===1?dates[0]:null
  const flags=[]
  if(!dates.length)flags.push('no original date established')
  if(dates.length>1)flags.push('conflicting first dates')
  if(selected.some(x=>x.type==='withdrawn authorisation'))flags.push('historical withdrawal')
  if(first&&selected.some(x=>['conversion','withdrawn authorisation','extension'].includes(x.type)&&x.date<first))
    flags.push('inconsistent event order')
  return {brand,jurisdiction,first,flags,events:selected,
    note:'Missing evidence is inconclusive. Compare only the requested brand. A historical decision does not establish current availability.'}
}
export function gap(us,eu){
  if(us.jurisdiction!=='US'||eu.jurisdiction!=='EU')throw Error('Wrong comparison order')
  if(!us.first||!eu.first||[us,eu].some(x=>x.flags.includes('inconsistent event order')))return null
  return (Date.parse(day(eu.first))-Date.parse(day(us.first)))/86400000
}
export function forxiga(rows){
  const r=rows.find(r=>r.id==='A2.2')
  if(!r||!r.EC||!r.EMA||!r.review.includes('2012-11-11'))throw Error('Recheck Forxiga evidence')
  const base={type:'first',indication:r.original_US,brand:'Forxiga',jurisdiction:'EU'}
  const events=[{...base,date:r.eu,source:r.EC,locator:'Product information section 9'},
                {...base,date:'2012-11-11',source:r.EMA,locator:'EMA overview'}]
  return {...timeline(events,'Forxiga','EU'),reviewedChoice:r.eu,choiceNote:r.review}
}

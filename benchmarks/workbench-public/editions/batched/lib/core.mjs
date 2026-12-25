// SPDX-License-Identifier: Apache-2.0
import {createHash} from 'node:crypto'
import {readFileSync} from 'node:fs'
export function requireThat(ok,message) {
  if(!ok) throw new Error(message)
}
export function label(x,name='label'){
  requireThat(typeof x==='string' && x===x.trim() && x.length>0 && !/[\x00-\x1f\x7f]/.test(x),'Invalid '+name)
  return x
}
export function one(x,choices,name='value'){
  requireThat(choices.includes(x),'Invalid '+name+' ('+choices.join(', ')+')')
  return x
}
export function integer(x,name='count',min=0){
  requireThat(Number.isSafeInteger(x)&&x>=min,'Invalid '+name)
  return x
}
export function array(x,name='array',min=0){
  requireThat(Array.isArray(x)&&x.length>=min,'Invalid '+name)
  return x
}
export function distinct(items,name='items'){
  requireThat(new Set(items).size===items.length,'Duplicate '+name)
  return items
}
export function indexBy(rows,name='records',field='id'){
  const index=new Map()
  for(const row of array(rows,name)){
    const id=label(row?.[field],name+' key')
    requireThat(!index.has(id),'Duplicate '+name+' key '+id)
    index.set(id,row)
  }
  return index
}
export function fields(x,required,optional=[]){
  requireThat(x&&typeof x==='object'&&!Array.isArray(x),'Expected record')
  for(const f of required) requireThat(Object.hasOwn(x,f),'Missing field '+f)
  for(const f of Object.keys(x)) requireThat(required.includes(f)||optional.includes(f),'Unexpected field '+f)
  return x
}
export function day(x){
  label(x,'day')
  requireThat(/^[1-9]\d{3}-\d\d-\d\d$/.test(x)&&Number.isFinite(Date.parse(x))&&
    new Date(x).toISOString().slice(0,10)===x,'Invalid calendar day '+x)
  return x
}
export function days(start,end){
  return (Date.parse(day(end))-Date.parse(day(start)))/86400000
}
export function sha(data){return createHash('sha256').update(data).digest('hex')}
export function json(path){return JSON.parse(readFileSync(path,'utf8'))}
export function encode(obj){return JSON.stringify(obj,null,2)+'\n'}
export function ordered(iter){return [...new Set(iter)].sort()}
export function pairs(ids) {
  return ids.flatMap((id,i)=>ids.slice(i+1).map(other=>[id,other]))
}
export function canonical(x) {
  if(x===null||typeof x!=='object'){
    requireThat(['number','string','boolean'].includes(typeof x)||x===null,'Not a JSON value')
    if(typeof x==='number')requireThat(Number.isFinite(x),'Not a finite number')
    return JSON.stringify(x)
  }
  if(Array.isArray(x))return '['+x.map(canonical).join(',')+']'
  return '{'+Object.keys(x).sort().map(k=>JSON.stringify(k)+':'+canonical(x[k])).join(',')+'}'
}
export function fingerprint(x){return sha(canonical(x))}

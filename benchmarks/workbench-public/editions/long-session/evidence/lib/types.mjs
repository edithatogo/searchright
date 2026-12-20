// SPDX-License-Identifier: Apache-2.0
export function number(value,{count=false,positive=false}={}) {
  if(value===null) return null
  if(typeof value !=='string' || !/^-?(?:0|[1-9]\d*)(?:\.\d+)?$/.test(value))
    throw Error('Invalid numeric input '+value)
  const result=Number(value)
  if(!Number.isFinite(result) || (count&&(!Number.isSafeInteger(result)||result<0)) ||
      (positive&&result<=0)) throw Error('Invalid numeric range '+value)
  return result
}
export const n=v=>number(v,{count:true,positive:true})
export const count=v=>number(v,{count:true})
export function day(s) {
  if(s===null)return null
  if(!/^\d{4}-\d\d-\d\d$/.test(s)||!Number.isFinite(Date.parse(s))
       ||new Date(s).toISOString().slice(0,10)!==s)throw Error('Invalid calendar day '+s)
  return s
}
export function pmid(id,url){
  if(!/^[1-9]\d{5,8}$/.test(id)||url!=='https://pubmed.ncbi.nlm.nih.gov/'+id+'/')
    throw Error('PMID and source disagree')
  return id
}
export function* entries(db,key) {
  for(const row of db.prepare('SELECT id,payload FROM record WHERE input=? ORDER BY ordinal').all(key))
    yield [row.id,JSON.parse(row.payload)]
}
